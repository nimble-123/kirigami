//! `select_single_full_key`: `SELECT SINGLE` that may not be unique.

use crate::util::{StreamItem, node_span, statement_stream, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "select_single_full_key",
    title: "Detect SELECT SINGLE which are possibily not unique",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `SELECT SINGLE` whose `WHERE` does not compare every key field of the \
                  database table (but the client) with `=` or `EQ`. Only database tables of the \
                  project are known; statements with a join are not checked, nor objects with \
                  syntax errors. A `\"#EC CI_NOORDER` pseudo comment behind the statement \
                  suppresses the finding.",
    bad_example: "SELECT SINGLE * FROM t100 INTO @DATA(ls_t100) WHERE sprsl = 'E'.",
    good_example: "SELECT SINGLE * FROM t100 INTO @DATA(ls_t100) WHERE sprsl = 'E' AND arbgb = 'Z' AND msgnr = '001'.",
    pragma: None,
    pseudo_comment: Some("CI_NOORDER"),
    options: &[OptionDoc {
        name: "allow_pseudo",
        description: "Allow the pseudo comment `\"#EC CI_NOORDER` (default true); if false, it is reported.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectSingleFullKey {
    pub allow_pseudo: bool,
}

impl Default for SelectSingleFullKey {
    fn default() -> Self {
        SelectSingleFullKey { allow_pseudo: true }
    }
}

fn compact(node: &SyntaxNode) -> String {
    node.text().to_string().split_whitespace().collect::<String>().to_ascii_uppercase()
}

fn words(select: &SyntaxNode) -> Vec<String> {
    select
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// The fields compared with `=` or `EQ` in the `WHERE` condition.
fn compared(select: &SyntaxNode) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut after_where = false;
    let mut cond = None;
    for e in select.children_with_tokens() {
        match e {
            NodeOrToken::Token(t) if t.text().eq_ignore_ascii_case("WHERE") => after_where = true,
            NodeOrToken::Node(n) if after_where => {
                cond = Some(n);
                break;
            }
            _ => {}
        }
    }
    let Some(cond) = cond else { return out };
    for c in std::iter::once(cond.clone())
        .chain(cond.descendants().skip(1))
        .filter(|n| n.kind() == K::ComparisonExpr)
    {
        let mut it = c.children_with_tokens().filter(|e| !e.kind().is_trivia());
        let Some(NodeOrToken::Node(left)) = it.next() else { continue };
        if left.kind() != K::PathExpr {
            continue;
        }
        let Some(NodeOrToken::Token(op)) = it.next() else { continue };
        let op = op.text().to_ascii_uppercase();
        if op == "=" || op == "EQ" {
            out.insert(compact(&left));
        }
    }
    out
}

fn database_table(select: &SyntaxNode) -> Option<String> {
    let source = select.descendants().find(|n| n.kind() == K::SqlSource)?;
    let name = source.children().next().filter(|n| n.kind() == K::TypeName)?;
    Some(compact(&name))
}

impl Rule for SelectSingleFullKey {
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
        let root = file.syntax();
        if !root.descendants().any(|n| n.kind() == K::SelectStmt) {
            return;
        }
        if cx.registry.info(cx.file.id).syntax_errors {
            return;
        }
        let stream = statement_stream(root);
        let mut candidates = Vec::new();
        for (i, item) in stream.iter().enumerate() {
            let StreamItem::Statement(stmt) = item else { continue };
            if stmt.kind() != K::SelectStmt {
                continue;
            }
            let Some(select) = stmt.children().find(|n| n.kind() == K::SqlSelect) else { continue };
            if select.descendants().any(|n| n.kind() == K::SqlJoin) {
                continue;
            }
            let w = words(&select);
            if !w.windows(2).any(|p| p[0] == "SELECT" && p[1] == "SINGLE") {
                continue;
            }
            let Some(table) = database_table(&select) else { continue };
            if let Some(StreamItem::Comment(c)) = stream.get(i + 1)
                && c.text().contains("EC CI_NOORDER")
            {
                if !self.allow_pseudo {
                    candidates.push((stmt.clone(), select, table, true));
                }
                continue;
            }
            candidates.push((stmt.clone(), select, table, false));
        }
        if candidates.is_empty() {
            return;
        }
        let text = cx.file.text;
        let found = with_file_typer(cx, file, |ft| {
            let ddic = &ft.typer.ddic;
            let mut out = Vec::new();
            for (stmt, select, table, pseudo) in candidates {
                let own = node_span(&stmt);
                let end = stmt
                    .descendants_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| !t.kind().is_trivia())
                    .last()
                    .map_or(own.end, |t| u32::from(t.text_range().end()));
                let span = Span::new(own.start, end);
                let start = span;
                if pseudo {
                    out.push((start, true, 0, String::new()));
                    continue;
                }
                let Some(keys) = ddic.table_keys(&table) else { continue };
                let client = ddic.client_field(&table);
                let fields = compared(&select);
                let missing = keys
                    .iter()
                    .filter(|k| Some(*k) != client.as_ref())
                    .any(|k| !fields.contains(&k.to_ascii_uppercase()));
                if missing {
                    let end = span.end as usize;
                    let line_end = text[end..].find('\n').map_or(text.len(), |p| end + p);
                    let suffix = text[end..line_end].trim_start();
                    let newline = if !suffix.is_empty() && !suffix.starts_with('"') { "\n " } else { "" };
                    out.push((start, false, span.end, format!(" \"#EC CI_NOORDER{newline}")));
                }
            }
            out
        });
        for (span, pseudo, at, insert) in found {
            if pseudo {
                cx.report(span, "Pseudo comment not allowed");
            } else {
                cx.report_with_fix(
                    span,
                    "SELECT SINGLE possibily not unique",
                    Fix {
                        title: "Add \"#EC CI_NOORDER".into(),
                        edits: vec![TextEdit::insert(at, insert)],
                        safe: false,
                    },
                );
            }
        }
    }
}

declare_rule!(SelectSingleFullKey);
