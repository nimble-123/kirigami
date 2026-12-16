//! `modify_only_own_db_tables`: database changes to tables of others.

use crate::util::{is_plain_modify_from, node_span, statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::types::Type;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "modify_only_own_db_tables",
    title: "Modify only own DB tables",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `DELETE`, `UPDATE`, `INSERT` and `MODIFY` on database tables whose name \
                  does not match `own_tables` (case-insensitive), when the table is known or void, \
                  and with `report_dynamic` also on dynamic table names. See \
                  https://docs.abapopenchecks.org/checks/26/.",
    bad_example: "DELETE FROM mara WHERE matnr = '123456'.",
    good_example: "DELETE FROM yflight WHERE carrid = 'LH'.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "report_dynamic",
            description: "Report changes to tables with a dynamic name.",
        },
        OptionDoc {
            name: "own_tables",
            description: "The own tables as a regular expression.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModifyOnlyOwnDbTables {
    pub report_dynamic: bool,
    pub own_tables: String,
}

impl Default for ModifyOnlyOwnDbTables {
    fn default() -> Self {
        ModifyOnlyOwnDbTables {
            report_dynamic: true,
            own_tables: "^[yz]".to_string(),
        }
    }
}

impl Rule for ModifyOnlyOwnDbTables {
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
        let Ok(own) = RegexBuilder::new(&self.own_tables).case_insensitive(true).build() else { return };
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<Span> = Vec::new();
            for node in file.syntax().descendants() {
                let table = match node.kind() {
                    K::DeleteDatabaseStmt | K::UpdateDatabaseStmt | K::InsertDatabaseStmt | K::ModifyDatabaseStmt => {
                        node.descendants().find(|n| n.kind() == K::SqlSource)
                    }
                    K::ModifyInternalStmt if is_plain_modify_from(&node) => {
                        node.children().find(|n| n.kind() == K::PathExpr)
                    }
                    _ => continue,
                };
                let Some(table) = table else { continue };
                if table.children().any(|c| c.kind() == K::Dynamic) {
                    if self.report_dynamic {
                        out.push(span_of(&node));
                    }
                    continue;
                }
                let name = table.text().to_string().trim().to_ascii_uppercase();
                if name.is_empty() || own.is_match(&name) {
                    continue;
                }
                // MODIFY itab FROM wa on a data object
                if node.kind() == K::ModifyInternalStmt
                    && ft
                        .typer
                        .variable_type(&name, &kirigami_semantic::exprtype::place_of(&node))
                        .is_some()
                {
                    continue;
                }
                let registry = ft.typer.registry;
                let known = ["TABL", "VIEW"].iter().any(|t| registry.find(t, &name).is_some())
                    || registry.find_cds(&name).is_some();
                // abaplint opens the scope of `UPDATE` at the table name when
                // the table has a structure, and then looks for the table
                // reference in that new scope, where it is not.
                if node.kind() == K::UpdateDatabaseStmt
                    && registry.find("TABL", &name).is_some()
                    && matches!(ft.typer.ddic.lookup_table_or_view(&name), Type::Structure(_))
                {
                    continue;
                }
                if known || !ft.typer.ddic.in_error_namespace(&name) {
                    out.push(span_of(&node));
                }
            }
            out
        });
        for span in found {
            cx.report(span, META.title.to_string());
        }
    }
}

fn span_of(node: &kirigami_parser::abap::SyntaxNode) -> Span {
    kirigami_parser::abap::ast::Statement::cast(node.clone()).map_or_else(|| node_span(node), |s| statement_span(&s))
}

declare_rule!(ModifyOnlyOwnDbTables);
