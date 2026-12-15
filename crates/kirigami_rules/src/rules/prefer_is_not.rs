//! `prefer_is_not`: `a IS NOT INITIAL` instead of `NOT a IS INITIAL`.

use crate::util::{node_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_is_not",
    title: "Prefer IS NOT to NOT IS",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports comparisons negated with a leading `NOT`, such as \
                  `NOT a IS INITIAL`; a predicative method call (`NOT obj->is_valid( )`) and \
                  a negated parenthesized condition are fine. The fix moves the negation into \
                  `IS`, `IN` and `BETWEEN` or inverts `=`, `<>`, `<`, `>`, `<=` and `>=`.",
    bad_example: "IF NOT variable IS INITIAL.\nENDIF.",
    good_example: "IF variable IS NOT INITIAL.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferIsNot {}

const MESSAGE: &str = "Prefer IS NOT to NOT IS";

/// The direct significant tokens and nodes of a node.
fn parts(node: &SyntaxNode) -> Vec<kirigami_parser::abap::SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

fn fix(not: &SyntaxToken, comparison: &SyntaxNode) -> Option<Fix> {
    let p = parts(comparison);
    let op = p.get(1)?.as_token()?.clone();
    let upper = op.text().to_ascii_uppercase();
    let edit = match upper.as_str() {
        "IS" => {
            if p.get(2)?.as_token()?.text().eq_ignore_ascii_case("NOT") {
                return None;
            }
            TextEdit::insert(token_span(&op).end, " NOT")
        }
        "IN" | "BETWEEN" => TextEdit::insert(token_span(&op).start, "NOT "),
        "=" => TextEdit::replace(token_span(&op), "<>"),
        "<>" => TextEdit::replace(token_span(&op), "="),
        "<" => TextEdit::replace(token_span(&op), ">="),
        ">" => TextEdit::replace(token_span(&op), "<="),
        "<=" => TextEdit::replace(token_span(&op), ">"),
        ">=" => TextEdit::replace(token_span(&op), "<"),
        _ => return None,
    };
    let start = token_span(not).start;
    let next = node_span(comparison).start;
    Some(Fix::safe("Use IS NOT", vec![TextEdit::delete(Span::new(start, next)), edit]))
}

impl Rule for PreferIsNot {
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
        for node in file.syntax().descendants().filter(|n| n.kind() == K::NotExpr) {
            // a NOT inside another NOT belongs to the same comparison
            if node.parent().is_some_and(|p| p.kind() == K::NotExpr) || !in_abap_condition(&node) {
                continue;
            }
            let Some(not) = node.children_with_tokens().find_map(|e| e.into_token()).filter(|t| t.kind() == K::Keyword) else {
                continue;
            };
            let mut nots = 1;
            let mut inner = node.children().last();
            while let Some(n) = inner.clone().filter(|n| n.kind() == K::NotExpr) {
                nots += 1;
                inner = n.children().last();
            }
            let Some(inner) = inner else { continue };
            match inner.kind() {
                K::ParenExpr => continue,
                K::PathExpr if nots == 1 => continue,
                _ => {}
            }
            let fix = (nots == 1 && inner.kind() == K::ComparisonExpr)
                .then(|| fix(&not, &inner))
                .flatten();
            let span = token_span(&not);
            match fix {
                Some(f) => cx.report_with_fix(span, MESSAGE, f),
                None => cx.report(span, MESSAGE),
            }
        }
    }
}

/// Whether the condition is an ABAP one (`Cond`), not a `WHERE` of an
/// internal table or of SQL, which abaplint parses differently.
fn in_abap_condition(node: &SyntaxNode) -> bool {
    if node.ancestors().any(|a| format!("{:?}", a.kind()).starts_with("Sql")) {
        return false;
    }
    let mut root = node.clone();
    while let Some(p) = root
        .parent()
        .filter(|p| matches!(p.kind(), K::LogicalExpr | K::NotExpr | K::ParenExpr))
    {
        root = p;
    }
    let mut e = root.prev_sibling_or_token();
    while let Some(el) = e {
        if !el.kind().is_trivia() {
            return !el.as_token().is_some_and(|t| {
                t.kind() == K::Keyword
                    && ["WHERE", "HAVING", "ON"].iter().any(|w| t.text().eq_ignore_ascii_case(w))
            });
        }
        e = el.prev_sibling_or_token();
    }
    true
}

declare_rule!(PreferIsNot);
