//! `message_exists`: `MESSAGE` and `RAISE … MESSAGE` name a message class
//! and number that exist.

use crate::util::{direct_tokens, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::info::message_reference as reference;
use kirigami_semantic::xml::{T100Message, placeholder_count};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "message_exists",
    title: "Check MESSAGE exists",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks that the message class and number of `MESSAGE` and `RAISE … MESSAGE` \
                  exist, with as many `WITH` values as the text has placeholders, and that \
                  the message class of `REPORT … MESSAGE-ID` exists. Only static names are \
                  checked, and message classes outside the error namespace only if the \
                  project or its dependencies have them.",
    bad_example: "MESSAGE e999(zmsg).",
    good_example: "MESSAGE e001(zmsg).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check_placeholders",
        description: "Compare the number of WITH values with the placeholders of the text.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MessageExists {
    pub check_placeholders: bool,
}

impl Default for MessageExists {
    fn default() -> MessageExists {
        MessageExists {
            check_placeholders: true,
        }
    }
}

/// A static reference to a message: the token abaplint reports on, the
/// message class (upper case) and the number.
fn with_count(stmt: &SyntaxNode) -> usize {
    let mut after_with = false;
    let mut count = 0;
    for e in stmt.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if t.kind().is_trivia() => {}
            rowan::NodeOrToken::Token(t) => {
                if after_with {
                    break;
                }
                after_with = t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("WITH");
            }
            rowan::NodeOrToken::Node(n) => {
                if after_with && n.kind() != K::MessageSpec {
                    count += 1;
                }
            }
        }
    }
    count
}

impl MessageExists {
    fn messages<'r>(&self, cx: &Context<'r>, class: &str) -> Option<&'r [T100Message]> {
        let registry = cx.registry;
        let object = registry.find("MSAG", class)?;
        Some(
            registry
                .files_of(object)
                .find(|(_, info)| info.metadata)
                .map_or(&[][..], |(_, info)| &info.messages[..]),
        )
    }

    fn check(&self, stmt: &Statement, cx: &Context<'_>, out: &mut Vec<(Span, String)>) {
        let node = stmt.syntax();
        if stmt.kind() == K::ReportStmt {
            let tokens: Vec<SyntaxToken> = direct_tokens(node).collect();
            let Some(i) = tokens
                .iter()
                .position(|t| t.text().eq_ignore_ascii_case("MESSAGE-ID"))
            else {
                return;
            };
            let Some(name) = tokens.get(i + 1) else { return };
            if self.messages(cx, name.text()).is_none()
                && cx.settings.error_namespace.contains(name.text())
            {
                out.push((
                    token_span(name),
                    format!("Message class \"{}\" not found", name.text()),
                ));
            }
            return;
        }
        let Some(spec) = node.children().find(|n| n.kind() == K::MessageSpec) else { return };
        let Some(r) = reference(&spec) else { return };
        let span = token_span(&r.token);
        let Some(messages) = self.messages(cx, &r.class) else {
            if cx.settings.error_namespace.contains(&r.class) {
                out.push((span, format!("Message class \"{}\" not found", r.class)));
            }
            return;
        };
        let Some(text) = messages.iter().find(|m| m.number == r.number) else {
            out.push((
                span,
                format!(
                    "Message number \"{}\" not found in class \"{}\"",
                    r.number, r.class
                ),
            ));
            return;
        };
        if self.check_placeholders {
            let expected = placeholder_count(&text.text);
            if with_count(node) != expected {
                out.push((
                    span,
                    format!("Message {}, expected {expected} WITH parameters", r.number),
                ));
            }
        }
    }
}

impl Rule for MessageExists {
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
        // abaplint checks an object only when all of its files parse.
        let registry = cx.registry;
        let broken = match registry.object_of(cx.file.id) {
            Some(o) => registry
                .files_of(o)
                .any(|(_, info)| !info.metadata && info.syntax_errors),
            None => registry.info(cx.file.id).syntax_errors,
        };
        if broken {
            return;
        }
        let mut out = Vec::new();
        for node in file.syntax().descendants() {
            if !matches!(
                node.kind(),
                K::MessageStmt | K::RaiseExceptionStmt | K::ReportStmt
            ) {
                continue;
            }
            if let Some(stmt) = Statement::cast(node) {
                self.check(&stmt, cx, &mut out);
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(MessageExists);
