//! `rfc_error_handling`: remote function calls that do not handle
//! `SYSTEM_FAILURE` and `COMMUNICATION_FAILURE`.

use crate::util::{direct_keyword, first_token_span, has_direct_keyword, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "rfc_error_handling",
    title: "RFC error handling",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CALL FUNCTION … DESTINATION` (and `STARTING NEW TASK`) without \
                  handlers for `SYSTEM_FAILURE` and `COMMUNICATION_FAILURE` (and \
                  `RESOURCE_FAILURE` with `DESTINATION IN GROUP`), and `error_message`, which \
                  RFC ignores. `IN BACKGROUND TASK` is not checked.",
    bad_example: "CALL FUNCTION 'ZRFC'\n  DESTINATION lv_rfc.",
    good_example: "CALL FUNCTION 'ZRFC'\n  DESTINATION lv_rfc\n  EXCEPTIONS\n    system_failure        = 1 MESSAGE msg\n    communication_failure = 2 MESSAGE msg\n    OTHERS                = 3.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "starting_new_task",
            description: "Also check STARTING NEW TASK without DESTINATION.",
        },
        OptionDoc {
            name: "error_message",
            description: "Report error_message in the EXCEPTIONS of an RFC.",
        },
        OptionDoc {
            name: "require_message",
            description: "Report SYSTEM_FAILURE and COMMUNICATION_FAILURE without MESSAGE.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RfcErrorHandling {
    pub starting_new_task: bool,
    pub error_message: bool,
    pub require_message: bool,
}

impl Default for RfcErrorHandling {
    fn default() -> RfcErrorHandling {
        RfcErrorHandling {
            starting_new_task: true,
            error_message: true,
            require_message: false,
        }
    }
}

/// The exceptions after `EXCEPTIONS`: name token and whether `MESSAGE`
/// follows.
fn exceptions(stmt: &Statement) -> Option<Vec<(SyntaxToken, bool)>> {
    let mut inside = false;
    let mut found = false;
    let mut out: Vec<(SyntaxToken, bool)> = Vec::new();
    for e in stmt.syntax().children_with_tokens() {
        if let Some(t) = e.as_token().filter(|t| t.kind() == K::Keyword) {
            inside = t.text().eq_ignore_ascii_case("EXCEPTIONS");
            found |= inside;
            continue;
        }
        let Some(n) = e.as_node().filter(|n| inside && n.kind() == K::NamedArg) else {
            continue;
        };
        let Some(name) = n
            .children_with_tokens()
            .filter_map(|x| x.into_token())
            .find(|t| t.kind() == K::Ident)
        else {
            continue;
        };
        if name.text().eq_ignore_ascii_case("MESSAGE") {
            if let Some(last) = out.last_mut() {
                last.1 = true;
            }
            continue;
        }
        let is_target = !n.children_with_tokens().any(|x| x.kind() == K::Operator);
        if is_target && out.last().is_some_and(|l| l.1) {
            continue;
        }
        out.push((name, false));
    }
    found.then_some(out)
}

impl Rule for RfcErrorHandling {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }

    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        if stmt.kind() != K::CallFunctionStmt {
            return;
        }
        let destination = direct_keyword(stmt.syntax(), "DESTINATION");
        let starting = has_direct_keyword(stmt, "STARTING");
        if destination.is_none() && (!starting || !self.starting_new_task) {
            return;
        }
        if has_direct_keyword(stmt, "BACKGROUND") {
            return;
        }
        let group = starting
            && destination.is_some()
            && stmt
                .tokens()
                .windows(3)
                .any(|w| w[0].text().eq_ignore_ascii_case("DESTINATION") && w[2].text().eq_ignore_ascii_case("GROUP"));
        let message = format!(
            "RFC error handling: At least one unhandled exception from SYSTEM_FAILURE, COMMUNICATION_FAILURE{}",
            if group { ", RESOURCE_FAILURE" } else { "" }
        );
        let at = first_token_span(stmt);
        let Some(list) = exceptions(stmt) else {
            cx.report(at, message);
            return;
        };
        let has = |n: &str| list.iter().any(|(t, _)| t.text().eq_ignore_ascii_case(n));
        if !has("SYSTEM_FAILURE")
            || !has("COMMUNICATION_FAILURE")
            || (group && !has("RESOURCE_FAILURE"))
        {
            cx.report(at, message);
        }
        if self.error_message
            && let Some((t, _)) = list.iter().rev().find(|(t, _)| t.text().eq_ignore_ascii_case("ERROR_MESSAGE"))
        {
            cx.report(
                token_span(t),
                "error_message is ignored in RFC, messages of type A, E and X raise SYSTEM_FAILURE, use system_failure = n MESSAGE msg",
            );
        }
        if self.require_message {
            for name in ["SYSTEM_FAILURE", "COMMUNICATION_FAILURE"] {
                if let Some((t, false)) = list.iter().rev().find(|(t, _)| t.text().eq_ignore_ascii_case(name)) {
                    let lower = name.to_ascii_lowercase();
                    cx.report(
                        token_span(t),
                        format!("{name} without MESSAGE, the error text is lost, use {lower} = n MESSAGE msg"),
                    );
                }
            }
        }
    }
}

declare_rule!(RfcErrorHandling);
