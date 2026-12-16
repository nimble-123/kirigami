//! `sort_empty_key`: statements that use the empty primary key of a table.

use crate::flow::plain_target;
use crate::util::{statement_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::types::{TableKey, TableKind, Type};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sort_empty_key",
    title: "Statement uses the empty primary key of a table",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `SORT` without `BY`, `DELETE ADJACENT DUPLICATES` without `COMPARING` and \
                  `READ TABLE`, `DELETE TABLE` and `MODIFY TABLE … FROM wa` on a standard table \
                  declared `WITH EMPTY KEY`: there is nothing to sort or compare by, and the key \
                  access always finds the first row. The fix adds `BY table_line` or \
                  `COMPARING table_line` for tables with an elementary row type.",
    bad_example: "DATA result TYPE STANDARD TABLE OF string WITH EMPTY KEY.\nSORT result.",
    good_example: "DATA result TYPE STANDARD TABLE OF string WITH EMPTY KEY.\nSORT result BY table_line.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "table_key_access",
        description: "Also report `READ TABLE`, `DELETE TABLE` and `MODIFY TABLE … FROM wa`.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SortEmptyKey {
    pub table_key_access: bool,
}

impl Default for SortEmptyKey {
    fn default() -> Self {
        SortEmptyKey { table_key_access: true }
    }
}

fn words(node: &SyntaxNode) -> Vec<String> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

impl Rule for SortEmptyKey {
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
        let key_access = self.table_key_access;
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String, Option<u32>, &'static str)> = Vec::new();
            for node in file.syntax().descendants() {
                let kind = node.kind();
                if !matches!(
                    kind,
                    K::SortStmt | K::DeleteInternalStmt | K::ReadTableStmt | K::ModifyInternalStmt
                ) {
                    continue;
                }
                let w = words(&node);
                let has = |x: &str| w.iter().any(|y| y == x);
                let table_key = matches!(kind, K::ReadTableStmt | K::DeleteInternalStmt | K::ModifyInternalStmt)
                    && has("TABLE")
                    && has("FROM")
                    && !has("INDEX")
                    && !has("USING");
                let (verb, addition): (String, Option<&'static str>) = if kind == K::SortStmt {
                    if has("BY") {
                        continue;
                    }
                    ("SORT without BY".to_string(), Some("BY"))
                } else if key_access && table_key {
                    (format!("{} TABLE ... FROM", w[0]), None)
                } else if kind == K::DeleteInternalStmt {
                    if !has("ADJACENT") || has("COMPARING") || has("USING") {
                        continue;
                    }
                    ("DELETE ADJACENT DUPLICATES without COMPARING".to_string(), Some("COMPARING"))
                } else {
                    continue;
                };
                let Some(target) = node.children().find(|c| c.kind() == K::PathExpr) else { continue };
                if !plain_target(&target) {
                    continue;
                }
                let Type::Table(t) = ft.type_of(&target) else { continue };
                if t.key != TableKey::Empty || t.kind != TableKind::Standard || Type::Table(t.clone()).is_generic() {
                    continue;
                }
                let Some(stmt) = Statement::cast(node.clone()) else { continue };
                let name = target.text().to_string().trim().to_string();
                let mut message = format!("{verb} on \"{name}\", a table with an empty primary key");
                if addition.is_none() {
                    message.push_str(", always finds the first row");
                }
                let elementary = !matches!(t.row, Type::Structure(_) | Type::Table(_))
                    && !t.row.is_void()
                    && !t.row.is_unknown()
                    && !t.row.is_generic();
                let insert_at = node
                    .descendants_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| !t.kind().is_trivia() && !matches!(t.kind(), K::Period | K::Comma))
                    .last()
                    .map(|t| u32::from(t.text_range().end()));
                let fix_at = if elementary { insert_at } else { None };
                out.push((statement_span(&stmt), message, fix_at.filter(|_| addition.is_some()), addition.unwrap_or("")));
            }
            out
        });
        for (span, message, at, addition) in found {
            match at {
                Some(at) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: format!("Add {addition} table_line"),
                        edits: vec![TextEdit::insert(at, format!(" {addition} table_line"))],
                        safe: true,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(SortEmptyKey);
