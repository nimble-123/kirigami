//! `parser_missing_space`: missing spaces that ABAP tolerates in a few
//! places only.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "parser_missing_space",
    title: "Parser Error, missing space",
    group: Group::Syntax,
    tags: &[Tag::Whitespace, Tag::SingleFile],
    severity: Severity::Error,
    description: "In a few places ABAP allows a missing space next to parentheses, brackets, \
                  string templates and literals; this rule requires the space consistently. \
                  One finding per statement, at the first missing space.",
    bad_example: "IF ( foo = 'bar').",
    good_example: "IF ( foo = 'bar' ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str = "Missing space between string or character literal and parentheses";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParserMissingSpace {}

fn is_sql(kind: K) -> bool {
    matches!(
        kind,
        K::SelectStmt
            | K::WithStmt
            | K::InsertDatabaseStmt
            | K::UpdateDatabaseStmt
            | K::ModifyDatabaseStmt
            | K::DeleteDatabaseStmt
            | K::OpenCursorStmt
            | K::FetchStmt
    )
}

fn is_cond(n: &SyntaxNode) -> bool {
    match n.kind() {
        K::ComparisonExpr | K::LogicalExpr | K::NotExpr => true,
        K::ParenExpr => n
            .children()
            .any(|c| matches!(c.kind(), K::ComparisonExpr | K::LogicalExpr | K::NotExpr)),
        _ => false,
    }
}

/// Whether a parenthesis or bracket belongs to an expression in which ABAP
/// accepts it without inner whitespace.
fn checked_paren(token: &SyntaxToken) -> bool {
    let Some(parent) = token.parent() else { return false };
    match parent.kind() {
        K::ArgList => parent.parent().is_some_and(|p| p.kind() == K::PathExpr),
        // `meth('X')`: a literal cannot be an offset, so this is a call
        K::OffsetLength => {
            parent
                .children_with_tokens()
                .any(|e| matches!(e.kind(), K::CharLiteral | K::StringLiteral))
                && !parent
                    .first_token()
                    .and_then(|t| t.prev_token())
                    .is_some_and(|p| p.text().ends_with('-') || p.text().ends_with('>'))
        }
        K::ParenExpr => is_cond(&parent),
        K::RowExpr | K::TableExpr => true,
        K::ConstructorExpr => parent
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("NEW")),
        _ => false,
    }
}

fn start(t: &SyntaxToken) -> u32 {
    t.text_range().start().into()
}

fn end(t: &SyntaxToken) -> u32 {
    t.text_range().end().into()
}

impl Rule for ParserMissingSpace {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }

    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        let node = stmt.syntax();
        let sql = is_sql(node.kind());
        let tokens: Vec<SyntaxToken> = node
            .descendants_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|t| !t.kind().is_trivia() && t.kind() != K::Pragma)
            .collect();
        let mut first: Option<u32> = None;
        let mut report = |at: u32| {
            if first.is_none_or(|f| at < f) {
                first = Some(at);
            }
        };
        // the outermost condition and whether a token is in a dynamic part
        let context = |t: &SyntaxToken| -> (Option<SyntaxNode>, bool) {
            let mut cond = None;
            let mut dynamic = false;
            for a in t.parent_ancestors().take_while(|a| a != node) {
                if a.kind() == K::Dynamic {
                    dynamic = true;
                }
                if !sql && is_cond(&a) {
                    cond = Some(a);
                }
            }
            (cond, dynamic)
        };
        let mut prev_context: Option<(Option<SyntaxNode>, bool)> = None;
        for (i, t) in tokens.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| &tokens[p]);
            let next = tokens.get(i + 1);
            let glued_prev = prev.is_some_and(|p| end(p) == start(t));
            let glued_next = next.is_some_and(|n| end(t) == start(n));
            match t.kind() {
                K::LParen if glued_next && checked_paren(t) => report(end(t)),
                K::RParen if glued_prev && checked_paren(t) => report(start(t)),
                K::RBracket if glued_prev && checked_paren(t) && prev.is_some_and(|p| p.kind() != K::LBracket) => {
                    report(start(t))
                }
                K::TemplateTail | K::TemplateMiddle if glued_prev => report(start(t)),
                _ => {}
            }
            if t.text() == "=" && prev.is_some_and(|p| p.kind() == K::RParen && end(p) == start(t)) {
                report(start(t));
            }
            let ctx = context(t);
            if t.text().starts_with('\'')
                && glued_prev
                && let (Some((pcond, pdyn)), (cond, dyn_)) = (&prev_context, &ctx)
                && cond.is_some()
                && cond == pcond
                && !pdyn
                && !dyn_
            {
                report(prev.map(end).unwrap_or(0));
            }
            prev_context = Some(ctx);
        }
        if let Some(at) = first {
            cx.report(Span::empty(at), MESSAGE);
        }
    }
}

declare_rule!(ParserMissingSpace);
