//! `invalid_table_index`: table index 0.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "invalid_table_index",
    title: "Invalid Table Index",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports the constant table index 0 in table expressions and `READ TABLE … \
                  INDEX`; ABAP counts from 1.",
    bad_example: "DATA(first) = table[ 0 ].\nREAD TABLE gt_stack ASSIGNING <ls_stack> INDEX 0.",
    good_example: "DATA(first) = table[ 1 ].\nREAD TABLE gt_stack ASSIGNING <ls_stack> INDEX 1.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InvalidTableIndex {}

impl Rule for InvalidTableIndex {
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
        let mut tokens = Vec::new();
        for node in file.syntax().descendants() {
            let significant: Vec<_> = node
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .collect();
            match node.kind() {
                K::TableExpr => {
                    // abaplint takes the first source of the expression: the
                    // index, or the value of the first key component
                    let first = match significant.as_slice() {
                        [_, index, _] if number(index).is_some() => number(index).map(|t| (t, true)),
                        [_, rest @ ..] => rest
                            .iter()
                            .find_map(|e| e.as_node().filter(|n| n.kind() == K::NamedArg))
                            .and_then(|arg| {
                                arg.children_with_tokens()
                                    .filter(|e| !e.kind().is_trivia())
                                    .skip_while(|e| e.kind() != K::Operator)
                                    .nth(1)
                                    .and_then(|e| number(&e))
                                    .map(|t| (t, false))
                            }),
                        _ => None,
                    };
                    if let Some((t, index)) = first
                        && t.kind() == K::Number
                        && t.text() == "0"
                    {
                        tokens.push((t, index));
                    }
                }
                K::ReadTableStmt => {
                    let mut after = significant.iter().skip_while(|e| {
                        !e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("INDEX"))
                    });
                    if let Some(t) = after.nth(1).and_then(number).as_ref()
                        && t.kind() == K::Number
                        && t.text() == "0"
                    {
                        tokens.push((t.clone(), true));
                    }
                }
                _ => {}
            }
        }
        for (token, index) in tokens {
            let span = token_span(&token);
            if index {
                cx.report_with_fix(
                    span,
                    "Table index starts from 1",
                    Fix::safe("Use index 1", vec![TextEdit::replace(span, "1")]),
                );
            } else {
                // abaplint also reports the value of a key component; 1 would
                // read another row
                cx.report(span, "Table index starts from 1");
            }
        }
    }
}

declare_rule!(InvalidTableIndex);

/// The number an element is: a `Number` token, or a literal of one.
fn number(e: &kirigami_parser::abap::SyntaxElement) -> Option<kirigami_parser::abap::SyntaxToken> {
    match e {
        rowan::NodeOrToken::Token(t) => Some(t.clone()),
        rowan::NodeOrToken::Node(n) if n.kind() == K::Literal => n
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| !t.kind().is_trivia())
            .filter(|t| t.kind() == K::Number),
        rowan::NodeOrToken::Node(_) => None,
    }
}
