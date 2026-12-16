//! `modify_key_only_table`: `MODIFY` on a database table whose fields are
//! all key fields.

use crate::util::{is_plain_modify_from, node_span, statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::ddic::DdicDef;
use kirigami_semantic::exprtype::place_of;
use kirigami_semantic::Registry;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "modify_key_only_table",
    title: "MODIFY on a table with key fields only",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `MODIFY dbtab FROM wa` and `MODIFY dbtab FROM TABLE itab` on a \
                  transparent table of the project whose fields are all key fields: such a row has \
                  nothing to change, `MODIFY` only ever inserts. Include structures marked as key \
                  count as key fields, an append structure of the table counts as non-key fields. \
                  Dynamic table names, unknown tables and `UPDATE` are not checked.",
    bad_example: "\" ztab: MANDT, ID, NAME - all key fields\nMODIFY ztab FROM @ls_row.",
    good_example: "INSERT ztab FROM @ls_row.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModifyKeyOnlyTable {}

fn definition<'r>(registry: &'r Registry, name: &str) -> Option<&'r DdicDef> {
    let id = registry.find("TABL", name)?;
    registry.files_of(id).find_map(|(_, i)| i.ddic.as_ref())
}

fn key_only(registry: &Registry, name: &str) -> bool {
    let Some(DdicDef::Table { tabclass, fields, .. }) = definition(registry, name) else { return false };
    if tabclass != "TRANSP" || fields.is_empty() || fields.iter().any(|f| !f.keyflag) {
        return false;
    }
    // an append structure adds non-key fields
    !registry.objects().iter().filter(|o| o.object_type == "TABL").any(|o| {
        o.files.iter().any(|f| {
            matches!(&registry.info(*f).ddic, Some(DdicDef::Table { tabclass, sqltab, .. })
                if tabclass == "APPEND" && sqltab.eq_ignore_ascii_case(name))
        })
    })
}

impl Rule for ModifyKeyOnlyTable {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let registry = cx.registry;
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for node in file.syntax().descendants() {
                let table = match node.kind() {
                    K::ModifyDatabaseStmt => node
                        .children()
                        .find(|n| n.kind() == K::SqlSource)
                        .filter(|t| !t.children().any(|c| c.kind() == K::Dynamic)),
                    K::ModifyInternalStmt if is_plain_modify_from(&node) => {
                        node.children().find(|n| n.kind() == K::PathExpr)
                    }
                    _ => continue,
                };
                let Some(table) = table else { continue };
                let name = table.text().to_string().trim().to_ascii_uppercase();
                if !key_only(registry, &name) || ft.typer.variable_type(&name, &place_of(&node)).is_some() {
                    continue;
                }
                out.push((
                    span_of(&node),
                    format!("Table {name} contains only key fields. Entries can be inserted, but not modified"),
                ));
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

fn span_of(node: &kirigami_parser::abap::SyntaxNode) -> Span {
    kirigami_parser::abap::ast::Statement::cast(node.clone()).map_or_else(|| node_span(node), |s| statement_span(&s))
}

declare_rule!(ModifyKeyOnlyTable);
