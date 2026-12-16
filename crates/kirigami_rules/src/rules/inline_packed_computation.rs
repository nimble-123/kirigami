//! `inline_packed_computation`: inline declarations from a computation with
//! calculation type `p`.

use crate::flow::{object_supported, plain_target};
use crate::rules::prefer_inline::literal_type;
use crate::rules::single_use_expression_temp::builtin_call;
use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "inline_packed_computation",
    title: "Inline declaration from a packed computation",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `DATA(x)` and `FINAL(x)` whose value is an arithmetic expression with \
                  calculation type `p`: at least one packed operand, all others of type `i`, `int8` \
                  or `p`. The declaration gets the type `p LENGTH 8 DECIMALS 0`, decimals and digits \
                  are lost. `VALUE`, `CONV` and `EXACT` operands count with their type.",
    bad_example: "DATA a TYPE p LENGTH 8 DECIMALS 2.\nDATA b TYPE p LENGTH 8 DECIMALS 2.\nDATA(diff) = a - b.",
    good_example: "DATA a TYPE p LENGTH 8 DECIMALS 2.\nDATA b TYPE p LENGTH 8 DECIMALS 2.\nDATA diff LIKE a.\ndiff = a - b.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InlinePackedComputation {}

fn parenthesized(node: &SyntaxNode) -> Option<SyntaxNode> {
    if !matches!(node.kind(), K::RowExpr | K::ParenExpr) {
        return None;
    }
    let mut inner = node.children();
    let first = inner.next()?;
    inner.next().is_none().then_some(first)
}

fn operators(node: &SyntaxNode) -> Vec<String> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| matches!(t.kind(), K::Operator | K::Keyword))
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn calculation_operand(t: &Type) -> bool {
    matches!(t, Type::Packed { .. } | Type::Integer { .. } | Type::Int8)
}

/// The types of the operands, `None` when one is not of type `i`, `int8`
/// or `p`, or not known.
fn operand_types(ft: &FileTyper<'_, '_>, node: &SyntaxNode, out: &mut Vec<Type>) -> Option<()> {
    if let Some(inner) = parenthesized(node) {
        return operand_types(ft, &inner, out);
    }
    let found = match node.kind() {
        K::BinaryExpr => {
            if operators(node).iter().any(|o| !matches!(o.as_str(), "+" | "-" | "*" | "/" | "DIV" | "MOD")) {
                return None;
            }
            for c in node.children() {
                operand_types(ft, &c, out)?;
            }
            return Some(());
        }
        K::UnaryExpr => {
            if operators(node).iter().any(|o| o != "+" && o != "-") {
                return None;
            }
            return operand_types(ft, &node.children().next()?, out);
        }
        K::PathExpr => match node.children().last() {
            Some(args) if args.kind() == K::ArgList => {
                if builtin_call(node, &args) {
                    return None;
                }
                ft.type_of(node)
            }
            _ if plain_target(node) => ft.type_of(node),
            _ => return None,
        },
        K::Literal => literal_type(node)?,
        K::ConstructorExpr => {
            let op = node.first_token()?.text().to_ascii_uppercase();
            if !matches!(op.as_str(), "VALUE" | "CONV" | "EXACT") {
                return None;
            }
            let ty = node.children().find(|c| c.kind() == K::TypeName)?;
            if ty.text().to_string().trim() == "#" {
                // only VALUE #( operand [OPTIONAL] )
                let body: Vec<_> = node
                    .children_with_tokens()
                    .filter(|e| !e.kind().is_trivia())
                    .skip_while(|e| !e.as_token().is_some_and(|t| t.text() == "("))
                    .skip(1)
                    .collect();
                let body = &body[..body.len().saturating_sub(1)];
                let operand = match body {
                    [NodeOrToken::Node(n)] => n.clone(),
                    [NodeOrToken::Node(n), NodeOrToken::Token(t)] if t.text().eq_ignore_ascii_case("OPTIONAL") => n.clone(),
                    _ => return None,
                };
                if op != "VALUE" {
                    return None;
                }
                ft.type_of(&operand)
            } else {
                ft.type_of(node)
            }
        }
        _ => return None,
    };
    if found.is_generic() || !calculation_operand(&found) {
        return None;
    }
    out.push(found);
    Some(())
}

impl Rule for InlinePackedComputation {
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
        if !object_supported(cx) {
            return;
        }
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for node in file.syntax().descendants().filter(|n| n.kind() == K::AssignmentStmt) {
                let children: Vec<_> = node.children().collect();
                let [target, source] = children.as_slice() else { continue };
                if target.kind() != K::InlineDecl
                    || !target
                        .first_token()
                        .is_some_and(|t| t.text().eq_ignore_ascii_case("DATA") || t.text().eq_ignore_ascii_case("FINAL"))
                {
                    continue;
                }
                let Some(name) = target
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .find(|t| t.kind() == K::Ident)
                else {
                    continue;
                };
                let mut source = source.clone();
                while let Some(inner) = parenthesized(&source) {
                    source = inner;
                }
                if source.kind() != K::BinaryExpr
                    || !operators(&source).iter().any(|o| matches!(o.as_str(), "+" | "-" | "*" | "/" | "DIV" | "MOD" | "**"))
                {
                    continue;
                }
                let mut types = Vec::new();
                if operand_types(ft, &source, &mut types).is_none()
                    || !types.iter().any(|t| matches!(t, Type::Packed { .. }))
                {
                    continue;
                }
                out.push((
                    token_span(&name),
                    format!(
                        "\"{}\" gets type p LENGTH 8 DECIMALS 0 from this packed computation, declare it with the operands' type or use CONV",
                        name.text()
                    ),
                ));
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(InlinePackedComputation);
