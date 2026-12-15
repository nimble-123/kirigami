//! `no_yoda_conditions`: the constant or the short operand on the left of
//! a comparison.

use crate::util::{has_syntax_errors, is_other_cond, join_tokens, node_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_yoda_conditions",
    title: "No Yoda conditions",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports comparisons with a constant or a simple operand on the left and a \
                  longer expression on the right, such as `IF 0 <> sy-subrc`. Not for `CP`, \
                  `CS`, `CA`, `CO` and their negations.",
    bad_example: "IF 0 <> sy-subrc.\nENDIF.",
    good_example: "IF sy-subrc <> 0.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "only_constants",
        description: "Only report a constant on the left side.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoYodaConditions {
    pub only_constants: bool,
}

/// The argument of `boolc( a = b )`, `boolx` or `xsdbool`, which the
/// parser reads as a named argument: a condition for abaplint.
fn is_builtin_condition(node: &SyntaxNode) -> bool {
    if node.kind() != K::NamedArg {
        return false;
    }
    let Some(list) = node.parent().filter(|p| p.kind() == K::ArgList) else { return false };
    if list.children().filter(|c| c.kind() == K::NamedArg).count() != 1 {
        return false;
    }
    list.parent()
        .filter(|p| p.kind() == K::PathExpr)
        .and_then(|p| p.first_token())
        .is_some_and(|t| ["BOOLC", "BOOLX", "XSDBOOL"].contains(&t.text().to_ascii_uppercase().as_str()))
}

fn is_constant(e: &SyntaxElement) -> bool {
    matches!(e.kind(), K::Literal | K::Number | K::CharLiteral | K::StringLiteral)
}

fn is_field_chain(e: &SyntaxElement) -> bool {
    match e {
        SyntaxElement::Node(n) => {
            n.kind() == K::PathExpr && !n.descendants().any(|d| d.kind() == K::ArgList)
        }
        SyntaxElement::Token(t) => t.kind() == K::Ident,
    }
}

/// abaplint's `concatTokensWithoutStringsAndComments` contains a blank.
fn has_space(e: &SyntaxElement) -> bool {
    let tokens: Vec<_> = match e {
        SyntaxElement::Node(n) => n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| {
                !t.kind().is_trivia()
                    && !t.kind().is_comment()
                    && !matches!(
                        t.kind(),
                        K::CharLiteral
                            | K::StringLiteral
                            | K::TemplateFull
                            | K::TemplateHead
                            | K::TemplateMiddle
                            | K::TemplateTail
                            | K::Pragma
                    )
            })
            .collect(),
        SyntaxElement::Token(_) => return false,
    };
    join_tokens(&tokens).contains(' ')
}

fn span_of(e: &SyntaxElement) -> Span {
    match e {
        SyntaxElement::Node(n) => node_span(n),
        SyntaxElement::Token(t) => crate::util::token_span(t),
    }
}

impl Rule for NoYodaConditions {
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
        if has_syntax_errors(cx) {
            return;
        }
        let mut out = Vec::new();
        for cmp in file
            .syntax()
            .descendants()
            .filter(|n| n.kind() == K::ComparisonExpr || is_builtin_condition(n))
        {
            // abaplint looks only at the outermost comparisons
            let nested = cmp
                .ancestors()
                .skip(1)
                .take_while(|n| !n.kind().is_statement())
                .any(|n| n.kind() == K::ComparisonExpr);
            if nested || is_other_cond(&cmp) {
                continue;
            }
            let parts: Vec<SyntaxElement> =
                cmp.children_with_tokens().filter(|e| !e.kind().is_trivia() && !e.kind().is_comment()).collect();
            let [left, op, right] = parts.as_slice() else { continue };
            let Some(op) = op.as_token() else { continue };
            if !matches!(op.kind(), K::Operator | K::Keyword) || right.kind() == K::Keyword {
                continue;
            }
            let operator = op.text().to_ascii_uppercase();
            if matches!(operator.as_str(), "IN" | "CP" | "NP" | "CS" | "NS" | "CA" | "NA" | "CO" | "CN") {
                continue;
            }
            let report = if self.only_constants {
                is_constant(left) && !is_constant(right)
            } else {
                (!has_space(left) && has_space(right)) || (is_constant(left) && is_field_chain(right))
            };
            if report {
                out.push(Span::new(span_of(left).start, span_of(right).end));
            }
        }
        for span in out {
            cx.report(span, "No Yoda conditions");
        }
    }
}

declare_rule!(NoYodaConditions);
