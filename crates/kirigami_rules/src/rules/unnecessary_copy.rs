//! `unnecessary_copy`: `DATA(a) = b.` with a single read of `a`.

use crate::flow::{Kind, Procedure, object_supported, plain_move};
use crate::rules::single_use_expression_temp::{Checker, SourceKind};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unnecessary_copy",
    title: "Unnecessary copy",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `DATA(a) = b.` when `a` is a local variable with exactly one more \
                  reference, a plain read, `b` is a plain data object (variable, constant, \
                  attribute or a chain of components and attributes, without calls, offsets, \
                  table expressions, field symbols or `->*`), the declaration runs before the read \
                  on every path and in the same loop, and `b` keeps its value until the read: no \
                  write to it, its address never taken, and for an attribute or other non-local \
                  `b` also no call and no write except to private variables in between. A \
                  constant `b` read in `IF`, `ELSEIF`, `WHILE`, `CHECK`, `CASE` or `WHEN` is left \
                  to constant_condition. Objects with syntax errors and procedures with dynamic \
                  code, `INCLUDE`, test seams, enhancements or native SQL are skipped. The fix \
                  deletes the declaration and reads `b` instead.",
    bad_example: "DATA(lv_name) = iv_name.\nrv_text = |Hello { lv_name }|.",
    good_example: "rv_text = |Hello { iv_name }|.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryCopy {}

fn is_condition(kind: K) -> bool {
    matches!(
        kind,
        K::IfStmt | K::ElseIfStmt | K::WhileStmt | K::CheckStmt | K::CaseStmt | K::WhenStmt
    )
}

impl Rule for UnnecessaryCopy {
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
                    if !v.inline || v.occurrences.len() != 1 || v.occurrences[0].kind != Kind::Read {
                        continue;
                    }
                    let read = &v.occurrences[0];
                    let declaration = &p.statements[v.declaration].node;
                    let Some((target, op, source)) = plain_move(declaration) else { continue };
                    if op != "=" || target.kind() != K::InlineDecl {
                        continue;
                    }
                    if ft.decl_type(v.decl).is_generic()
                        || !p.dominates(v.declaration, read.statement)
                        || !p.same_loop(v.declaration, read.statement)
                    {
                        continue;
                    }
                    let Some(data) = checker.data_source(&source) else { continue };
                    if data.base == Some(index)
                        || (data.kind == SourceKind::Immutable
                            && is_condition(p.statements[read.statement].node.kind()))
                        || !checker.unchanged_between(&data, v.declaration, read.statement, &read.token)
                    {
                        continue;
                    }
                    let source_text = source.text().to_string().trim().to_string();
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    found.push((
                        node_span(declaration),
                        format!("Unnecessary copy {name}, read {source_text} instead"),
                        Fix {
                            title: format!("Read {source_text} instead"),
                            edits: vec![
                                TextEdit::replace(token_span(&read.token), source_text.clone()),
                                delete_statement(text, node_span(declaration)),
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

declare_rule!(UnnecessaryCopy);
