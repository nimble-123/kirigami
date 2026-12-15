//! `implicit_start_of_selection`: processing statements before the first
//! event of an executable program.

use crate::util::{TopLevel, has_syntax_errors, statement_span, top_level_items};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::SyntaxNode;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "implicit_start_of_selection",
    title: "Implicit START-OF-SELECTION",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports statements of a program that run in the implicit \
                  `START-OF-SELECTION` event: add the event explicitly. Only for programs, \
                  not for includes.",
    bad_example: "REPORT zfoo.\nWRITE 'hello'.",
    good_example: "START-OF-SELECTION.\n  WRITE 'hello'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImplicitStartOfSelection {}

/// Whether the file is the source of a program that is not an include.
pub(crate) fn is_program(cx: &Context<'_>) -> bool {
    if cx.file.name.is_none_or(|n| n.object_type != "PROG" || !n.is_main()) {
        return false;
    }
    let registry = cx.registry;
    registry
        .object_of(cx.file.id)
        .is_some_and(|o| !registry.files_of(o).any(|(_, i)| i.program_include))
}

impl Rule for ImplicitStartOfSelection {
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
        if !is_program(cx) || has_syntax_errors(cx) {
            return;
        }
        let mut in_event = false;
        let mut first: Option<SyntaxNode> = None;
        let mut found = Vec::new();
        for item in top_level_items(file.syntax()) {
            match item {
                TopLevel::Event(_) => {
                    if !in_event {
                        found.extend(first.take());
                    }
                    first = None;
                    in_event = true;
                }
                TopLevel::Declaration => {}
                TopLevel::Normal(node) => {
                    first.get_or_insert(node);
                }
                TopLevel::Other => {
                    in_event = false;
                    first = None;
                }
            }
        }
        if !in_event {
            found.extend(first);
        }
        for node in found {
            if let Some(stmt) = Statement::cast(node) {
                cx.report(statement_span(&stmt), "Implicit START-OF-SELECTION");
            }
        }
    }
}

declare_rule!(ImplicitStartOfSelection);
