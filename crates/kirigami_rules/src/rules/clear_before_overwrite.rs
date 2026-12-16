//! `clear_before_overwrite`: `CLEAR` of a local variable whose next use
//! overwrites it completely.

use crate::flow::{Procedure, Variable, identical_types, is_reference, object_supported, plain_clear, plain_move, single_field};
use crate::rules::copy_chain::plain_create_object;
use crate::rules::prefer_inline::literal_type;
use crate::rules::single_use_expression_temp::Checker;
use crate::util::{delete_statement, node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "clear_before_overwrite",
    title: "CLEAR before overwrite",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `CLEAR v.` of a local variable of a method, form or function module \
                  whose address is never taken and that is not passed by reference, when the next \
                  reference to `v` overwrites it completely in the same block (`v = …` or \
                  `CREATE OBJECT v`) and only direct statements of the block lie between them. \
                  Inside `TRY` the overwrite must follow directly and must not be able to raise an \
                  exception. Objects with syntax errors or macros and procedures with dynamic \
                  parts, includes, test seams, enhancements or native SQL are not checked. The fix \
                  removes the `CLEAR`.",
    bad_example: "CLEAR lv_name.\nlv_name = iv_name.",
    good_example: "lv_name = iv_name.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearBeforeOverwrite {}

/// The statement assigns the whole variable at the token.
fn overwrites(node: &SyntaxNode, token: &SyntaxToken) -> bool {
    if let Some((target, op, _)) = plain_move(node) {
        return op == "=" && single_field(&target).as_ref() == Some(token);
    }
    plain_create_object(node).is_some_and(|(target, _)| single_field(&target).as_ref() == Some(token))
}

/// Passed to a call other than to a pass-by-value parameter.
fn passed_by_reference(checker: &Checker<'_, '_, '_>, p: &Procedure<'_>, v: &Variable<'_>) -> bool {
    v.reads().any(|r| {
        let in_parameters = r.token.parent_ancestors().any(|a| {
            matches!(a.kind(), K::ArgList | K::ParamGroup)
                || (a.kind() == K::ConstructorExpr
                    && a.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW")))
        });
        in_parameters && !checker.passed_by_value(&p.statements[r.statement].node, &r.token)
    })
}

/// `v = w.` or `v = literal.` without conversion, or a reference copy.
fn cannot_raise(checker: &Checker<'_, '_, '_>, node: &SyntaxNode, ty: &Type) -> bool {
    let Some((_, _, source)) = plain_move(node) else { return false };
    let field = single_field(&source);
    let source_ty = match &field {
        Some(f) => Some(checker.ft.variable(f.text(), node)),
        None if source.kind() == K::Literal => literal_type(&source),
        None => None,
    };
    source_ty.is_some_and(|s| identical_types(&s, ty) || (is_reference(&s) && is_reference(ty) && field.is_some()))
}

impl Rule for ClearBeforeOverwrite {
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
        let info = cx.registry.info(cx.file.id);
        if info.symbols.decls.is_empty() || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, String, Fix)> = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                let checker = Checker { p: &p, ft, info };
                for v in &p.locals {
                    let ty = ft.decl_type(v.decl);
                    if v.escapes()
                        || matches!(&ty, Type::Table(t) if t.header_line)
                        || passed_by_reference(&checker, &p, v)
                    {
                        continue;
                    }
                    let occ = &v.occurrences;
                    for (i, pair) in occ.windows(2).enumerate() {
                        let (clear, next) = (&pair[0], &pair[1]);
                        let node = &p.statements[clear.statement].node;
                        let next_node = &p.statements[next.statement].node;
                        if plain_clear(node).is_none_or(|t| t != clear.token)
                            || Statement::cast(node.clone()).is_none_or(|s| s.chain().is_some())
                            || occ.iter().enumerate().any(|(j, o)| j != i + 1 && o.statement == next.statement)
                            || !overwrites(next_node, &next.token)
                        {
                            continue;
                        }
                        let Some(between) = p.straight_between(clear.statement, next.statement) else {
                            continue;
                        };
                        let in_try = node
                            .ancestors()
                            .take_while(|a| a != &p.block)
                            .any(|a| matches!(a.kind(), K::TryBlock | K::CatchSystemExceptionsBlock));
                        if in_try && (!between.is_empty() || !cannot_raise(&checker, next_node, &ty)) {
                            continue;
                        }
                        let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                        let span = node_span(node);
                        found.push((
                            span,
                            format!("CLEAR of {name}, which is overwritten before it is read"),
                            Fix {
                                title: "Remove the CLEAR".to_string(),
                                edits: vec![delete_statement(text, span)],
                                safe: true,
                            },
                        ));
                    }
                }
            }
            found
        });
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(ClearBeforeOverwrite);
