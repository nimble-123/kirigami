//! `strict_sql`: `INTO`/`APPENDING` last in strict mode Open SQL.

use crate::util::{concat_node, join_tokens, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "strict_sql",
    title: "Strict SQL",
    group: Group::Upport,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Strict SQL: INTO or APPENDING must be the last clause of a SELECT, after WHERE and \
                  ORDER BY; BYPASSING BUFFER and CONNECTION then follow it. Interfaces and type pools \
                  are left out.",
    bad_example: "SELECT * FROM ztabl INTO TABLE @rt_content WHERE type = @iv_type.",
    good_example: "SELECT * FROM ztabl WHERE type = @iv_type INTO TABLE @rt_content.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrictSql {}

fn start(e: &SyntaxElement) -> u32 {
    e.text_range().start().into()
}

fn end(e: &SyntaxElement) -> u32 {
    e.text_range().end().into()
}

fn is_word(e: &SyntaxElement, word: &str) -> bool {
    e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// The parts of a SELECT that strict mode cares about.
struct Parts {
    into: SyntaxNode,
    /// The condition after WHERE.
    cond: Option<SyntaxElement>,
    order: Option<SyntaxNode>,
    /// Where the clauses WHERE, ORDER BY, GROUP BY, HAVING, FIELDS and FOR
    /// ALL ENTRIES start.
    clauses: Vec<u32>,
    /// BYPASSING BUFFER and CONNECTION …: their tokens.
    options: Vec<Vec<SyntaxToken>>,
}

fn parts(select: &SyntaxNode) -> Option<Parts> {
    let children: Vec<SyntaxElement> = select
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect();
    let into = select.children().find(|n| n.kind() == K::SqlInto)?;
    let mut parts = Parts { into, cond: None, order: None, clauses: Vec::new(), options: Vec::new() };
    for (i, e) in children.iter().enumerate() {
        let next = children.get(i + 1);
        if is_word(e, "WHERE") {
            parts.clauses.push(start(e));
            parts.cond = next.cloned();
        } else if e.kind() == K::SqlOrderBy {
            parts.clauses.push(start(e));
            parts.order = e.as_node().cloned();
        } else if is_word(e, "GROUP")
            || is_word(e, "HAVING")
            || is_word(e, "FIELDS")
            || (is_word(e, "FOR") && next.is_some_and(|n| is_word(n, "ALL")))
        {
            parts.clauses.push(start(e));
        } else if is_word(e, "BYPASSING") && next.is_some_and(|n| is_word(n, "BUFFER")) {
            let tokens = [e, next.unwrap()].iter().filter_map(|x| x.as_token().cloned()).collect();
            parts.options.push(tokens);
        } else if is_word(e, "CONNECTION")
            && let Some(n) = next
        {
            let mut tokens = vec![e.as_token().cloned().unwrap()];
            match n {
                SyntaxElement::Token(t) => tokens.push(t.clone()),
                SyntaxElement::Node(n) => tokens.extend(crate::util::node_tokens(n)),
            }
            parts.options.push(tokens);
        }
    }
    Some(parts)
}

impl Rule for StrictSql {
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
        if cx.file.name.is_some_and(|n| matches!(n.object_type.as_str(), "INTF" | "TYPE")) {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind() == K::SelectStmt) {
            let Some(select) = stmt.children().find(|n| n.kind() == K::SqlSelect) else { continue };
            let Some(p) = parts(&select) else { continue };
            let into_start: u32 = p.into.text_range().start().into();
            let into_end: u32 = p.into.text_range().end().into();
            let into_text = concat_node(&p.into);
            let cond = p.cond.as_ref().filter(|c| start(c) > into_start);
            let Some(cond) = cond else {
                // INTO is last: BYPASSING BUFFER and CONNECTION go behind it
                for option in &p.options {
                    let (Some(first), Some(last)) = (option.first(), option.last()) else { continue };
                    let option_start: u32 = first.text_range().start().into();
                    let option_end: u32 = last.text_range().end().into();
                    if option_start >= into_start {
                        continue;
                    }
                    if !p.clauses.iter().any(|&c| c >= option_end && c < into_start) {
                        continue;
                    }
                    let text = join_tokens(option);
                    let message = if text.to_ascii_uppercase().starts_with("CONNECTION") {
                        "CONNECTION must follow INTO/APPENDING in strict SQL"
                    } else {
                        "BYPASSING BUFFER must follow INTO/APPENDING in strict SQL"
                    };
                    let edits = vec![
                        TextEdit::delete(Span::new(trim_back(cx.text(), option_start), option_end)),
                        TextEdit::insert(into_end, format!(" {text}")),
                    ];
                    out.push((token_span(first), message, edits));
                }
                continue;
            };
            let mut last = end(cond);
            if let Some(order) = &p.order {
                last = last.max(order.text_range().end().into());
            }
            let edits = vec![
                TextEdit::delete(Span::new(trim_back(cx.text(), into_start), into_end)),
                TextEdit::insert(last, format!(" {into_text}")),
            ];
            let Some(first) = select.first_token() else { continue };
            out.push((token_span(&first), "INTO/APPENDING must be last in strict SQL", edits));
        }
        for (span, message, edits) in out {
            cx.report_with_fix(span, message, Fix::safe("Move to the end", edits));
        }
    }
}

declare_rule!(StrictSql);

/// Includes the blanks before `pos` on the same line, so that moving a clause
/// leaves no double blank behind.
fn trim_back(text: &str, pos: u32) -> u32 {
    let head = &text[..pos as usize];
    let trimmed = head.trim_end_matches([' ', '\t']);
    if trimmed.is_empty() || trimmed.ends_with('\n') || trimmed.ends_with('\r') {
        pos
    } else {
        trimmed.len() as u32
    }
}
