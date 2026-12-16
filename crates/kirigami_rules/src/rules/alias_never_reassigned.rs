//! `alias_never_reassigned`: `DATA(a) = b.` where neither `a` nor `b`
//! changes afterwards.

use crate::flow::{Kind, Procedure, object_supported, plain_move};
use crate::rules::single_use_expression_temp::{Checker, SourceKind};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "alias_never_reassigned",
    title: "Alias never reassigned",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `DATA(a) = b.` when `a` is a local variable with at least two more \
                  references, all plain reads (no address taken, no field symbol bound, not \
                  passed to `USING`, `CHANGING` or `EXPORTING`), the declaration runs before \
                  every read on every path, and `b` is a local variable or a component of one \
                  whose address is never taken and that is not written after the declaration, \
                  or a constant or `me`. A constant `b` read in `IF`, `ELSEIF`, `WHILE`, \
                  `CHECK`, `CASE` or `WHEN` is left to constant_condition. Objects with syntax \
                  errors and procedures with dynamic code, `INCLUDE`, test seams, enhancements \
                  or native SQL are skipped. The fix deletes the declaration and reads `b` \
                  instead of `a`.",
    bad_example: "DATA(lo_file) = lo_input.\nlo_file->read( ).\nrv_name = lo_file->get_name( ).",
    good_example: "lo_input->read( ).\nrv_name = lo_input->get_name( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AliasNeverReassigned {}

fn is_condition(kind: K) -> bool {
    matches!(
        kind,
        K::IfStmt | K::ElseIfStmt | K::WhileStmt | K::CheckStmt | K::CaseStmt | K::WhenStmt
    )
}

impl Rule for AliasNeverReassigned {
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
                    let reads = &v.occurrences;
                    if !v.inline
                        || reads.len() < 2
                        || reads.iter().any(|r| r.kind != Kind::Read)
                        || reads.iter().any(|r| !p.dominates(v.declaration, r.statement))
                    {
                        continue;
                    }
                    let declaration = &p.statements[v.declaration].node;
                    let Some((target, op, source)) = plain_move(declaration) else { continue };
                    if op != "=" || target.kind() != K::InlineDecl {
                        continue;
                    }
                    let Some(data) = checker.data_source(&source) else { continue };
                    if data.base == Some(index)
                        || data.kind == SourceKind::Volatile
                        || (data.kind == SourceKind::Immutable
                            && reads.iter().any(|r| is_condition(p.statements[r.statement].node.kind())))
                    {
                        continue;
                    }
                    if data.kind == SourceKind::Local
                        && let Some(base) = data.base.map(|b| &p.locals[b])
                        && (base.escapes() || base.writes().any(|w| w.statement >= v.declaration))
                    {
                        continue;
                    }
                    let source_text = source.text().to_string().trim().to_string();
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    let mut edits = vec![delete_statement(text, node_span(declaration))];
                    edits.extend(
                        reads
                            .iter()
                            .map(|r| TextEdit::replace(token_span(&r.token), source_text.clone())),
                    );
                    found.push((
                        node_span(declaration),
                        format!("{name} is a copy of {source_text}, and neither changes"),
                        Fix {
                            title: format!("Read {source_text} instead"),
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

declare_rule!(AliasNeverReassigned);
