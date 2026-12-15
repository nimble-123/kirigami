//! `align_pseudo_comments`: pseudo comments `"#EC` end in column 72.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "align_pseudo_comments",
    title: "Align pseudo comments",
    group: Group::Whitespace,
    tags: &[Tag::SingleFile, Tag::Whitespace, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Align code inspector pseudo comments in statements: a pseudo comment of up \
                  to 10 characters starts in column 61, a longer one ends in column 71, when \
                  the statement before ends left of that column.",
    bad_example: "WRITE 'sdf'. \"#EC sdf",
    good_example: "WRITE 'sdf'.                                                \"#EC sdf",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AlignPseudoComments {}

impl Rule for AlignPseudoComments {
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
        let lines = cx.file.lines;
        // the end of the statement before, as abaplint moves comments
        // inside a statement in front of it
        let mut previous_end: Option<u32> = None;
        for e in file.syntax().descendants_with_tokens() {
            let Some(t) = e.into_token() else {
                continue;
            };
            match t.kind() {
                K::Period | K::Comma
                    if t.parent().is_some_and(|p| p.kind().is_statement() || p.kind() == K::ChainStmt) =>
                {
                    previous_end = Some(token_span(&t).end);
                }
                K::QuoteComment | K::PseudoComment if t.text().starts_with("\"#") => {
                    let Some(end) = previous_end else {
                        continue;
                    };
                    let length = t.text().chars().count() as u32;
                    let expected = if length > 10 { 72u32.saturating_sub(length) } else { 61 };
                    let span = token_span(&t);
                    let col = lines.position(span.start).column;
                    if lines.position(end).column >= expected || col == expected {
                        continue;
                    }
                    let edit = if col < expected {
                        TextEdit::insert(span.start, " ".repeat((expected - col) as usize))
                    } else {
                        TextEdit::delete(Span::new(span.start - (col - expected), span.start))
                    };
                    cx.report_with_fix(
                        span,
                        format!("Align pseudo comment to column {expected}"),
                        Fix::safe("Align the pseudo comment", vec![edit]),
                    );
                }
                _ => {}
            }
        }
    }
}

declare_rule!(AlignPseudoComments);
