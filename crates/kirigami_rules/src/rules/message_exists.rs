//! `message_exists`: `MESSAGE` and `RAISE … MESSAGE` name a message class
//! and number that exist.

use crate::util::{direct_tokens, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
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
struct Reference {
    token: SyntaxToken,
    class: String,
    number: String,
}

/// The text of a character literal without its quotes.
fn literal(node: &SyntaxNode) -> Option<String> {
    let text = node.text().to_string();
    let text = text.trim();
    (text.len() >= 2 && text.starts_with('\'') && text.ends_with('\''))
        .then(|| text[1..text.len() - 1].to_string())
}

/// The reference in a `MessageSpec`, if it names class and number statically.
fn reference(spec: &SyntaxNode) -> Option<Reference> {
    let first = direct_tokens(spec).next()?;
    if first.kind() == K::Keyword && first.text().eq_ignore_ascii_case("ID") {
        // ID 'class' TYPE … NUMBER '001'
        let operands: Vec<SyntaxNode> = spec.children().collect();
        let class = literal(operands.first()?)?.to_ascii_uppercase();
        let after_number = spec
            .children_with_tokens()
            .skip_while(|e| {
                !e.as_token()
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("NUMBER"))
            })
            .skip(1)
            .find_map(|e| e.into_node())?;
        let raw = after_number.text().to_string();
        let raw = raw.trim();
        let number = if raw.len() == 3 && raw.bytes().all(|b| b.is_ascii_digit()) {
            raw.to_string()
        } else {
            literal(&after_number)?.to_ascii_uppercase()
        };
        return Some(Reference {
            token: first,
            class,
            number,
        });
    }
    // e001(class)
    let text = first.text();
    let b = text.as_bytes();
    let type_and_number = b.len() == 4
        && b"iweaxsIWEAXS".contains(&b[0])
        && b[1..].iter().all(u8::is_ascii_digit);
    if !type_and_number {
        return None;
    }
    let tokens: Vec<SyntaxToken> = direct_tokens(spec).collect();
    let open = tokens.iter().position(|t| t.kind() == K::LParen)?;
    let close = tokens.iter().rposition(|t| t.kind() == K::RParen)?;
    let class: String = tokens[open + 1..close].iter().map(|t| t.text()).collect();
    Some(Reference {
        number: text[1..].to_string(),
        class: class.to_ascii_uppercase(),
        token: first,
    })
}

/// The number of values after `WITH`.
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
