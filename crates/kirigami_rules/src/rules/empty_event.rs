//! `empty_event`: selection-screen and list events without statements.

use super::implicit_start_of_selection::is_program;
use crate::util::{TopLevel, has_syntax_errors, statement_span, top_level_items};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::SyntaxNode;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "empty_event",
    title: "Empty event",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports events such as `START-OF-SELECTION` without processing \
                  statements; declarations do not count. Only for programs, not for includes.",
    bad_example: "REPORT zfoo.\nSTART-OF-SELECTION.\n  PERFORM sdf.\n  COMMIT WORK.\n\nEND-OF-SELECTION.",
    good_example: "REPORT zfoo.\nSTART-OF-SELECTION.\n  PERFORM sdf.\n  COMMIT WORK.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EmptyEvent {}

impl Rule for EmptyEvent {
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
        let mut current: Option<SyntaxNode> = None;
        let mut empty = true;
        let mut found = Vec::new();
        for item in top_level_items(file.syntax()) {
            match item {
                TopLevel::Event(node) => {
                    if empty {
                        found.extend(current.take());
                    }
                    current = Some(node);
                    empty = true;
                }
                TopLevel::Declaration => {}
                TopLevel::Normal(_) => empty = false,
                TopLevel::Other => {
                    if empty {
                        found.extend(current.take());
                    }
                    current = None;
                    empty = true;
                }
            }
        }
        if empty {
            found.extend(current);
        }
        for node in found {
            if let Some(stmt) = Statement::cast(node) {
                cx.report(statement_span(&stmt), "Empty event");
            }
        }
    }
}

declare_rule!(EmptyEvent);
