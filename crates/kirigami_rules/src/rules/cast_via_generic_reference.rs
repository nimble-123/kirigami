//! `cast_via_generic_reference`: a down cast from a local reference that
//! only holds a copy of another reference.

use crate::flow::{Procedure, object_supported, plain_data, plain_move, single_field};
use crate::rules::single_use_expression_temp::Checker;
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::typing::Typer;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cast_via_generic_reference",
    title: "Cast via generic reference",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `DATA o TYPE REF TO object. o = r. … x ?= o.` when `o` is a local \
                  variable declared with `DATA` without `VALUE` and not chained, typed `REF TO \
                  object` or a reference to the static type of `r` or a supertype of it, has exactly \
                  one write `o = r.` and one read, the whole source of `x ?= o.`, and its address \
                  is never taken; `x` is not declared inline; `r` is a plain object reference that \
                  keeps its value until the cast (as in unnecessary_copy); `o = r.` runs before the \
                  cast on every path and in the same loop; and `x ?= r.` is valid. Objects with \
                  syntax errors and procedures with dynamic code, `INCLUDE`, test seams, \
                  enhancements or native SQL are skipped. The fix deletes the declaration and \
                  `o = r.` and casts `r` directly.",
    bad_example: "DATA lo_object TYPE REF TO object.\nlo_object = io_node.\nTRY.\n    lo_leaf ?= lo_object.\n  CATCH cx_sy_move_cast_error.\nENDTRY.",
    good_example: "TRY.\n    lo_leaf ?= io_node.\n  CATCH cx_sy_move_cast_error.\nENDTRY.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CastViaGenericReference {}

fn is_object_reference(t: &Type) -> bool {
    matches!(t, Type::ObjectRef(_) | Type::GenericObjectRef)
}

/// `sub` is `sup`, a subclass of it or implements it.
fn is_subtype(typer: &Typer<'_>, sub: &str, sup: &str) -> bool {
    sub.eq_ignore_ascii_case(sup)
        || typer.lineage(sub).iter().any(|c| c.name.eq_ignore_ascii_case(sup))
        || typer.all_interfaces(sub).iter().any(|i| i.eq_ignore_ascii_case(sup))
}

fn is_supertype(typer: &Typer<'_>, sup: &Type, sub: &Type) -> bool {
    match (sup, sub) {
        (Type::GenericObjectRef, _) => true,
        (Type::ObjectRef(a), Type::ObjectRef(b)) => is_subtype(typer, b, a),
        _ => false,
    }
}

/// `target ?= source.` is statically valid.
fn castable(typer: &Typer<'_>, source: &Type, target: &Type) -> bool {
    match (source, target) {
        (Type::GenericObjectRef, _) | (_, Type::GenericObjectRef) => true,
        (Type::ObjectRef(s), Type::ObjectRef(t)) => {
            let (Some(sd), Some(td)) = (typer.class(s), typer.class(t)) else { return false };
            sd.interface || td.interface || is_subtype(typer, s, t) || is_subtype(typer, t, s)
        }
        _ => false,
    }
}

/// The target is one field, not declared inline: its token.
fn single_target(target: &kirigami_parser::abap::SyntaxNode) -> Option<kirigami_parser::abap::SyntaxToken> {
    if target.kind() != K::PathExpr {
        return None;
    }
    let mut tokens = target
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia());
    let first = tokens.next()?;
    (tokens.next().is_none() && first.kind() == K::Ident).then_some(first)
}

impl Rule for CastViaGenericReference {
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
                for (index, v) in p.locals.iter().enumerate() {
                    let declaration = &p.statements[v.declaration].node;
                    let ty = ft.decl_type(v.decl);
                    let mut writes = v.writes();
                    let mut reads = v.reads();
                    let (Some(write), None, Some(read), None) = (writes.next(), writes.next(), reads.next(), reads.next())
                    else {
                        continue;
                    };
                    if v.inline
                        || !plain_data(declaration)
                        || Statement::cast(declaration.clone()).is_none_or(|s| s.chain().is_some())
                        || v.escapes()
                        || !is_object_reference(&ty)
                    {
                        continue;
                    }
                    let (Some((a_target, a_op, a_source)), Some((c_target, c_op, c_source))) = (
                        plain_move(&p.statements[write.statement].node),
                        plain_move(&p.statements[read.statement].node),
                    ) else {
                        continue;
                    };
                    if a_op != "="
                        || c_op != "?="
                        || single_target(&a_target).as_ref() != Some(&write.token)
                        || single_field(&c_source).as_ref() != Some(&read.token)
                        || c_target.kind() == K::InlineDecl
                        || c_target.descendants().any(|n| n.kind() == K::InlineDecl)
                        || !p.dominates(write.statement, read.statement)
                        || !p.same_loop(write.statement, read.statement)
                    {
                        continue;
                    }
                    let Some(data) = checker.data_source(&a_source) else { continue };
                    let target = ft.type_of(&c_target);
                    if data.base == Some(index)
                        || !is_object_reference(&data.ty)
                        || !is_supertype(&ft.typer, &ty, &data.ty)
                        || !castable(&ft.typer, &data.ty, &target)
                        || !checker.unchanged_between(&data, write.statement, read.statement, &read.token)
                    {
                        continue;
                    }
                    let source_text = a_source.text().to_string().trim().to_string();
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    let cast = &p.statements[read.statement].node;
                    found.push((
                        node_span(cast),
                        format!("Cast {source_text} directly instead of via {name}"),
                        Fix {
                            title: format!("Cast {source_text} directly"),
                            edits: vec![
                                delete_statement(text, node_span(declaration)),
                                delete_statement(text, node_span(&p.statements[write.statement].node)),
                                TextEdit::replace(token_span(&read.token), source_text.clone()),
                            ],
                            safe: false,
                        },
                    ));
                }
            }
            found
        });
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(CastViaGenericReference);
