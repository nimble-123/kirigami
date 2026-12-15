//! `reduce_string_templates`: string templates that can be simpler.

use crate::util::{starts_outer_source, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "reduce_string_templates",
    title: "Reduce string templates",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports string templates nested in a template, constant strings embedded \
                  without formatting, and `&&` between a template and one more operand on \
                  the same line.",
    bad_example: "WRITE |{ |sdf| }|.\nWRITE |{ 'sdf' }|.",
    good_example: "WRITE |sdf|.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReduceStringTemplates {}

/// The first operand of an expression, as abaplint's right-recursive
/// `Source` has it as a direct child.
fn first_operand(node: &SyntaxNode) -> Option<SyntaxNode> {
    let mut cur = node.clone();
    while cur.kind() == K::BinaryExpr {
        cur = cur.first_child()?;
    }
    Some(cur)
}

fn is_constant_string(node: &SyntaxNode) -> bool {
    node.kind() == K::Literal
        && node
            .first_token()
            .is_some_and(|t| matches!(t.kind(), K::CharLiteral | K::StringLiteral))
        // a text symbol `'...'(001)` is no constant string
        && !node.children_with_tokens().any(|e| e.kind() == K::LParen)
}

impl Rule for ReduceStringTemplates {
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
        let mut out: Vec<(Span, &str)> = Vec::new();
        let mut walk = file.syntax().preorder();
        while let Some(event) = walk.next() {
            let rowan::WalkEvent::Enter(node) = event else {
                continue;
            };
            match node.kind() {
                K::TemplateExpr => {
                    walk.skip_subtree();
                    for embed in node.children().filter(|n| n.kind() == K::TemplateEmbed) {
                        let Some(source) = embed.first_child() else {
                            continue;
                        };
                        let Some(first) = first_operand(&source) else {
                            continue;
                        };
                        if first.kind() == K::TemplateExpr
                            && let Some(t) = first.first_token() {
                                out.push((token_span(&t), "Nested string templates, reduce"));
                            }
                        let formatted = embed
                            .children_with_tokens()
                            .filter(|e| !e.kind().is_trivia())
                            .count()
                            > 1;
                        if !formatted && is_constant_string(&first)
                            && let Some(t) = first.first_token() {
                                out.push((token_span(&t), "Constant string in text template, reduce"));
                            }
                    }
                }
                K::BinaryExpr => self.check_concat(&node, &mut out),
                _ => {}
            }
        }
        out.sort_by_key(|(s, _)| s.start);
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

impl ReduceStringTemplates {
    fn check_concat(&self, node: &SyntaxNode, out: &mut Vec<(Span, &'static str)>) {
        let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
        if parts.len() != 3 || parts[0].kind() != K::TemplateExpr {
            return;
        }
        let Some(op) = parts[1].as_token().filter(|t| t.text() == "&&") else {
            return;
        };
        if parts[2].kind() == K::BinaryExpr || !starts_outer_source(node, false) {
            return;
        }
        if !node.text().contains_char('\n') {
            out.push((token_span(op), "Reduce template, remove \"&&\""));
        }
    }
}

declare_rule!(ReduceStringTemplates);
