//! `select_add_order_by`: `SELECT` into a table without `ORDER BY`.

use crate::util::{concat_tokens, statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::types::{TableKind, Type};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "select_add_order_by",
    title: "SELECT add ORDER BY",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `SELECT` without `ORDER BY`: without it the database returns the rows in \
                  any order, which differs between databases. Not reported: `SELECT SINGLE`, a \
                  single aggregate (`COUNT(*)`), targets that are sorted or hashed tables, and \
                  `FOR ALL ENTRIES` with a join or where `ORDER BY PRIMARY KEY` is not possible \
                  (the field list lacks key fields of the table). With `FOR ALL ENTRIES` the \
                  message asks for `ORDER BY PRIMARY KEY`.",
    bad_example: "SELECT field1, field2 FROM table INTO TABLE @DATA(table) WHERE field3 = @value.",
    good_example: "SELECT field1, field2 FROM table INTO TABLE @DATA(table) WHERE field3 = @value ORDER BY field1, field2.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "skip_for_all_entries",
        description: "Do not report `SELECT … FOR ALL ENTRIES` (default false).",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectAddOrderBy {
    pub skip_for_all_entries: bool,
}

const AGGREGATES: &[&str] = &["COUNT", "SUM", "MIN", "MAX", "AVG"];

fn text_upper(n: &SyntaxNode) -> String {
    n.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

impl Rule for SelectAddOrderBy {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let mut candidates = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind() == K::SelectStmt) {
            let Some(select) = stmt.children().find(|n| n.kind() == K::SqlSelect) else {
                continue;
            };
            let Some(st) = Statement::cast(stmt.clone()) else { continue };
            let concat = concat_tokens(&st).to_ascii_uppercase();
            if concat.starts_with("SELECT SINGLE ") {
                continue;
            }
            let fae = concat.contains(" FOR ALL ENTRIES ");
            if fae && self.skip_for_all_entries {
                continue;
            }
            let fields: Vec<_> = select.descendants().filter(|n| n.kind() == K::SqlField).collect();
            if fields.len() == 1
                && let Some(first) = fields[0].children().next()
                && first.kind() == K::SqlFunc
                && first
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .find(|t| !t.kind().is_trivia())
                    .is_some_and(|t| AGGREGATES.contains(&t.text().to_ascii_uppercase().as_str()))
            {
                continue;
            }
            if select.descendants().any(|n| n.kind() == K::SqlOrderBy) {
                continue;
            }
            if fae && select.descendants().any(|n| n.kind() == K::SqlJoin) {
                continue;
            }
            candidates.push((st, select, fae));
        }
        if candidates.is_empty() {
            return;
        }
        let found = with_file_typer(cx, file, |ft| {
            candidates
                .into_iter()
                .filter(|(_, select, fae)| {
                    if target_sorted_or_hashed(ft, select) {
                        return false;
                    }
                    !*fae || primary_key_allowed(ft, select)
                })
                .map(|(st, _, fae)| (statement_span(&st), fae))
                .collect::<Vec<_>>()
        });
        for (span, fae) in found {
            cx.report(span, if fae { "Add ORDER BY PRIMARY KEY" } else { "Add ORDER BY" });
        }
    }
}

fn target_sorted_or_hashed(ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>, select: &SyntaxNode) -> bool {
    let Some(into) = select.children().find(|n| n.kind() == K::SqlInto) else {
        return false;
    };
    let is_table = into
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .any(|t| t.text().eq_ignore_ascii_case("TABLE"));
    if !is_table {
        return false;
    }
    let Some(target) = into.children().find(|n| n.kind() == K::PathExpr) else {
        return false;
    };
    matches!(ft.type_of(&target), Type::Table(t) if matches!(t.kind, TableKind::Sorted | TableKind::Hashed))
}

/// `FOR ALL ENTRIES` allows only `ORDER BY PRIMARY KEY`, which needs the
/// key fields (but the client) in the field list.
fn primary_key_allowed(ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>, select: &SyntaxNode) -> bool {
    let Some(list) = select.children().find(|n| n.kind() == K::SqlFieldList) else {
        return false;
    };
    let text = text_upper(&list);
    if text == "*" || (text.ends_with("~*") && text[..text.len() - 2].chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
        return true;
    }
    let sources: Vec<_> = select
        .children()
        .filter(|n| n.kind() == K::SqlSource)
        .collect();
    if sources.len() != 1 || sources[0].descendants().any(|n| n.kind() == K::SqlJoin) {
        return false;
    }
    let Some(table) = sources[0].children().find(|n| n.kind() == K::TypeName).map(|n| text_upper(&n)) else {
        return false;
    };
    let ddic = &ft.typer.ddic;
    let Some(keys) = ddic.table_keys(&table) else {
        return false;
    };
    if keys.is_empty() {
        return false;
    }
    let mut selected = HashSet::new();
    for f in list.children().filter(|n| n.kind() == K::SqlField) {
        // without `AS alias`
        let code: String = f
            .children_with_tokens()
            .take_while(|e| !e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("AS")))
            .filter_map(|e| match e {
                NodeOrToken::Node(n) => Some(text_upper(&n)),
                NodeOrToken::Token(t) if !t.kind().is_trivia() => Some(t.text().to_ascii_uppercase()),
                _ => None,
            })
            .collect();
        let code = match code.find('~') {
            Some(i) => code[i + 1..].to_string(),
            None => code,
        };
        selected.insert(code);
    }
    let client = ddic.client_field(&table);
    keys.iter()
        .all(|k| client.as_deref() == Some(k.as_str()) || selected.contains(&k.to_ascii_uppercase()))
}

declare_rule!(SelectAddOrderBy);
