//! `clear_after_declaration`: `CLEAR` of a local variable that is still
//! initial since its declaration.

use crate::flow::{Kind, Procedure, initial_at_first_reference, object_supported, plain_clear};
use crate::util::{delete_part, node_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "clear_after_declaration",
    title: "CLEAR after declaration",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `CLEAR x.` of a local variable of a method, form or function module \
                  when the `CLEAR` is the first reference after `DATA x TYPE …` without `VALUE`, or \
                  after `DATA(x) = VALUE t( ).`, and neither is in a loop (a `DATA(x) = VALUE t( )` \
                  may be in the same loop when it runs before the `CLEAR`). Objects with syntax \
                  errors or macros and procedures with dynamic parts, includes, test seams, \
                  enhancements or native SQL are not checked. The fix removes the `CLEAR`.",
    bad_example: "DATA lv_count TYPE i.\nCLEAR lv_count.",
    good_example: "DATA lv_count TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearAfterDeclaration {}

impl Rule for ClearAfterDeclaration {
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
        let mut found: Vec<(Span, String, Fix)> = Vec::new();
        for p in Procedure::all(file, info) {
            if !p.supported {
                continue;
            }
            for v in &p.locals {
                let Some(first) = v.occurrences.first() else { continue };
                let node = &p.statements[first.statement].node;
                if first.kind != Kind::Write
                    || plain_clear(node).is_none_or(|t| t != first.token)
                    || !initial_at_first_reference(&p, v, first.statement)
                {
                    continue;
                }
                let name = &cx.text()[v.decl.span.start as usize..v.decl.span.end as usize];
                let Some(stmt) = Statement::cast(node.clone()) else { continue };
                // a part of a chain starts where the chain starts
                let start = stmt.chain().map_or_else(|| node_span(node).start, |c| node_span(c.syntax()).start);
                let span = Span::new(start, node_span(node).end);
                let fix = Fix {
                    title: "Remove the CLEAR".to_string(),
                    edits: vec![delete_part(cx.text(), &stmt)],
                    safe: true,
                };
                found.push((span, format!("CLEAR of {name}, which is still initial"), fix));
            }
        }
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(ClearAfterDeclaration);
