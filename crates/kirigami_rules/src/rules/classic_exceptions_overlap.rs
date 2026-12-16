//! `classic_exceptions_overlap`: classic exceptions with the same return code.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "classic_exceptions_overlap",
    title: "Classic exceptions overlap when catching",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the first classic exception in an `EXCEPTIONS` list whose return \
                  code another exception of the list already has: when debugging it helps to \
                  know which exception was raised.",
    bad_example: "CALL FUNCTION 'SOMETHING'\n  EXCEPTIONS\n    system_failure        = 1 MESSAGE lv_message\n    communication_failure = 1 MESSAGE lv_message\n    resource_failure      = 1\n    OTHERS                = 1.",
    good_example: "CALL FUNCTION 'SOMETHING'\n  EXCEPTIONS\n    system_failure        = 1 MESSAGE lv_message\n    communication_failure = 2 MESSAGE lv_message\n    resource_failure      = 3\n    OTHERS                = 4.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClassicExceptionsOverlap {}

const GROUPS: &[&str] = &["EXPORTING", "IMPORTING", "TABLES", "CHANGING", "RECEIVING", "EXCEPTIONS"];

impl Rule for ClassicExceptionsOverlap {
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
        let mut out = Vec::new();
        for node in file.syntax().descendants() {
            if !(node.kind().is_statement() || node.kind() == K::ParamGroup) {
                continue;
            }
            // the code of each exception of one EXCEPTIONS list
            let mut list: Option<HashSet<String>> = None;
            let mut done = false;
            for e in node.children_with_tokens() {
                match e {
                    rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                        let word = t.text().to_ascii_uppercase();
                        if GROUPS.contains(&word.as_str()) {
                            list = (word == "EXCEPTIONS").then(HashSet::new);
                            done = false;
                        }
                    }
                    rowan::NodeOrToken::Node(n) if n.kind() == K::NamedArg && !done => {
                        let Some(seen) = list.as_mut() else { continue };
                        let tokens: Vec<_> = n
                            .descendants_with_tokens()
                            .filter_map(|e| e.into_token())
                            .filter(|t| !t.kind().is_trivia())
                            .collect();
                        let Some(code) = tokens
                            .iter()
                            .skip_while(|t| t.kind() != K::Operator)
                            .nth(1)
                            .filter(|t| t.kind() == K::Number)
                        else {
                            continue;
                        };
                        let code = code.text().to_ascii_uppercase();
                        if seen.contains(&code) {
                            if let Some(first) = tokens.first() {
                                out.push((token_span(first), format!("Exception overlap, {code}")));
                            }
                            done = true;
                        } else {
                            seen.insert(code);
                        }
                    }
                    _ => {}
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(ClassicExceptionsOverlap);
