//! `redundant_cast`: `CAST` of a reference that already has the type.

use crate::flow::object_supported;
use crate::rules::single_use_expression_temp::tokens_of;
use crate::util::{node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "redundant_cast",
    title: "Redundant Cast",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `CAST` expressions whose operand, a variable or attribute, is already a \
                  reference to the target class or interface of the cast. Objects with syntax \
                  errors are skipped. The fix replaces the expression with its operand.",
    bad_example: "DATA ref TYPE REF TO lcl.\nDATA(copy) = CAST lcl( ref ).",
    good_example: "DATA ref TYPE REF TO lcl.\nDATA(copy) = ref.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RedundantCast {}

impl Rule for RedundantCast {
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
            for cast in file.syntax().descendants().filter(|n| n.kind() == K::ConstructorExpr) {
                if !cast.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("CAST")) {
                    continue;
                }
                let nodes: Vec<_> = cast.children().collect();
                let [ty, source] = nodes.as_slice() else { continue };
                if ty.kind() != K::TypeName || source.kind() != K::PathExpr {
                    continue;
                }
                // a variable or attribute: no calls, offsets, table expressions or dereferences
                let tokens = tokens_of(source);
                if source.children().next().is_some()
                    || tokens.last().is_none_or(|t| t.kind() != K::Ident)
                    || tokens.iter().any(|t| t.text() == "*" || t.text().starts_with('<'))
                {
                    continue;
                }
                // CAST #( ) takes the type of the assignment target
                let target = if ty.text().to_string().trim() == "#" {
                    match cast.parent().and_then(|p| crate::flow::plain_move(&p)) {
                        Some((t, op, s)) if op == "=" && s == cast && t.kind() == K::PathExpr => ft.type_of(&t),
                        _ => continue,
                    }
                } else {
                    ft.type_of(&cast)
                };
                let (Type::ObjectRef(target), Type::ObjectRef(operand)) = (target, ft.type_of(source))
                else {
                    continue;
                };
                if !target.eq_ignore_ascii_case(&operand) {
                    continue;
                }
                out.push((node_span(&cast), source.text().to_string().trim().to_string()));
            }
            out
        });
        for (span, source) in found {
            cx.report_with_fix(
                span,
                "Redundant CAST expression".to_string(),
                Fix {
                    title: "Remove the CAST".to_string(),
                    edits: vec![TextEdit::replace(span, source)],
                    safe: true,
                },
            );
        }
    }
}

declare_rule!(RedundantCast);
