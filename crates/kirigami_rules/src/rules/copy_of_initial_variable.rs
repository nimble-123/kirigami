//! `copy_of_initial_variable`: assignments from a local variable that is
//! always initial.

use crate::flow::{
    Procedure, identical_types, initial_declaration, is_reference, object_supported, plain_clear, plain_move,
    plain_target, single_field,
};
use crate::util::{delete_part, delete_statement, node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "copy_of_initial_variable",
    title: "Copy of initial variable",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `x = v.` when `v` is a local variable declared with `DATA` without \
                  `VALUE` or with `DATA(v) = VALUE t( ).`, never changed except by `CLEAR v.`, \
                  never escaping, read only there, and `x` and `v` are references or have identical \
                  types. Objects with syntax errors or macros and procedures with dynamic parts \
                  are not checked. The fix removes the declaration and the `CLEAR`s and writes \
                  `CLEAR x.`",
    bad_example: "DATA lo_empty TYPE REF TO zcl_node.\nro_result = lo_empty.",
    good_example: "CLEAR ro_result.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CopyOfInitialVariable {}

impl Rule for CopyOfInitialVariable {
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
                for v in &p.locals {
                    let declaration = &p.statements[v.declaration].node;
                    let chained = |n: &kirigami_parser::abap::SyntaxNode| {
                        Statement::cast(n.clone()).is_some_and(|s| s.chain().is_some())
                    };
                    let reads: Vec<_> = v.reads().collect();
                    if initial_declaration(&p, v).is_none()
                        || chained(declaration)
                        || v.escapes()
                        || reads.len() != 1
                        || v.writes().any(|w| {
                            let n = &p.statements[w.statement].node;
                            plain_clear(n).is_none_or(|t| t != w.token) || chained(n)
                        })
                    {
                        continue;
                    }
                    let read = reads[0];
                    let node = &p.statements[read.statement].node;
                    let Some((target, operator, source)) = plain_move(node) else { continue };
                    if operator != "=" || single_field(&source).is_none_or(|t| t != read.token) || !plain_target(&target)
                    {
                        continue;
                    }
                    let ty = ft.decl_type(v.decl);
                    let target_type = ft.type_of(&target);
                    if target_type.is_void() || target_type.is_unknown() {
                        continue;
                    }
                    if !(is_reference(&ty) && is_reference(&target_type)) && !identical_types(&ty, &target_type) {
                        continue;
                    }
                    let Some(decl_stmt) = Statement::cast(declaration.clone()) else { continue };
                    let target_text = target.text().to_string();
                    let mut edits = vec![
                        delete_part(text, &decl_stmt),
                        TextEdit::replace(node_span(node), format!("CLEAR {}.", target_text.trim())),
                    ];
                    for w in v.writes() {
                        edits.push(delete_statement(text, node_span(&p.statements[w.statement].node)));
                    }
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    found.push((
                        node_span(node),
                        format!("{name} is always initial, use CLEAR"),
                        Fix {
                            title: "Use CLEAR".to_string(),
                            edits,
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

declare_rule!(CopyOfInitialVariable);
