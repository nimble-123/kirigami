//! `omit_receiving`: `RECEIVING` in a functional method call.

use crate::util::{direct_keyword, node_span, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "omit_receiving",
    title: "Omit RECEIVING",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `RECEIVING` in a call with parentheses that has no `EXCEPTIONS`; \
                  assign the result instead. The fix does so for a method call statement \
                  with only `EXPORTING` and `RECEIVING`.",
    bad_example: "upload_pack(\n  EXPORTING\n    io_client = lo_client\n  RECEIVING\n    rt_objects = et_objects ).",
    good_example: "et_objects = upload_pack( io_client = lo_client ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OmitReceiving {}

fn group<'n>(groups: &'n [SyntaxNode], word: &str) -> Option<&'n SyntaxNode> {
    groups.iter().find(|g| direct_keyword(g, word).is_some())
}

fn fix(cx: &Context<'_>, stmt: &Statement, args: &SyntaxNode, groups: &[SyntaxNode]) -> Option<Fix> {
    let text = cx.text();
    let call = args.parent()?;
    if stmt.kind() != K::CallStmt
        || call.parent().as_ref() != Some(stmt.syntax())
        || call.last_child().as_ref() != Some(args)
        || stmt.chain().is_some()
        || group(groups, "IMPORTING").is_some()
        || group(groups, "CHANGING").is_some()
    {
        return None;
    }
    if stmt
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| t.kind() == K::Pragma)
    {
        return None;
    }
    let receiving = group(groups, "RECEIVING")?;
    let target = receiving
        .children()
        .find(|n| n.kind() == K::NamedArg)?
        .children()
        .last()?;
    if target.descendants().any(|n| n.kind() == K::TableExpr) {
        return None;
    }
    let lines = cx.file.lines;
    let span = node_span(args);
    let first = lines.position(span.start).line as usize - 1;
    let last = lines.position(span.end).line as usize - 1;
    if (first..=last).any(|l| {
        let row = lines.line_text(l);
        row.starts_with('*') || row.contains('"')
    }) {
        return None;
    }
    let open = args.first_token()?;
    let open_end = token_span(&open).end;
    let params_end = node_span(groups.last()?).end;
    let mut edits = vec![TextEdit::insert(
        statement_span(stmt).start,
        format!("{} = ", node_span(&target).text(text)),
    )];
    match group(groups, "EXPORTING") {
        Some(exporting) => {
            let keyword = direct_keyword(exporting, "EXPORTING")?;
            let inputs_end = node_span(exporting.children().last().as_ref()?).end;
            edits.push(TextEdit::delete(Span::new(open_end, token_span(&keyword).end)));
            edits.push(TextEdit::delete(Span::new(inputs_end, params_end)));
        }
        None => edits.push(TextEdit::delete(Span::new(open_end, params_end))),
    }
    Some(Fix::safe("Omit RECEIVING", edits))
}

impl Rule for OmitReceiving {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        for stmt in file.statements() {
            // abaplint looks only at the outermost argument lists
            let outermost = stmt.syntax().descendants().filter(|n| {
                n.kind() == K::ArgList
                    && !n
                        .ancestors()
                        .skip(1)
                        .take_while(|a| a != stmt.syntax())
                        .any(|a| a.kind() == K::ArgList)
            });
            for args in outermost {
                let groups: Vec<SyntaxNode> =
                    args.children().filter(|n| n.kind() == K::ParamGroup).collect();
                let Some(receiving) = group(&groups, "RECEIVING")
                    .and_then(|g| direct_keyword(g, "RECEIVING"))
                else {
                    continue;
                };
                if group(&groups, "EXCEPTIONS").is_some() {
                    continue;
                }
                let span = token_span(&receiving);
                match fix(cx, &stmt, &args, &groups) {
                    Some(f) => cx.report_with_fix(span, "Omit RECEIVING", f),
                    None => cx.report(span, "Omit RECEIVING"),
                }
            }
        }
    }
}

declare_rule!(OmitReceiving);
