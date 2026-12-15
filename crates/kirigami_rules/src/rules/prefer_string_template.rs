//! `prefer_string_template`: string templates instead of `&&` with
//! literals.

use crate::util::{concat_node, node_span, starts_outer_source, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_string_template",
    title: "Prefer string template",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `&&` concatenations with a character or string literal; the fix \
                  writes one string template.",
    bad_example: "DATA(s) = 'Hello ' && name && '!'.",
    good_example: "DATA(s) = |Hello { name }!|.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferStringTemplate {}

/// The text of a plain literal operand (`'…'` or `` `…` ``).
fn literal(e: &SyntaxElement) -> Option<String> {
    let tokens: Vec<_> = match e {
        rowan::NodeOrToken::Token(t) => vec![t.clone()],
        rowan::NodeOrToken::Node(n) => crate::util::node_tokens(n),
    };
    let [t] = tokens.as_slice() else { return None };
    let text = t.text();
    let delimiter = text.chars().next().filter(|c| *c == '\'' || *c == '`')?;
    (text.len() >= 2 && text.ends_with(delimiter)).then(|| text.to_string())
}

/// The content of a template operand without embedded expressions, as
/// written (already escaped).
fn plain_template(e: &SyntaxElement) -> Option<String> {
    let tokens: Vec<_> = match e {
        rowan::NodeOrToken::Token(t) => vec![t.clone()],
        rowan::NodeOrToken::Node(n) => crate::util::node_tokens(n),
    };
    let [t] = tokens.as_slice() else { return None };
    let text = t.text();
    if text.len() < 2 || !text.starts_with('|') || !text.ends_with('|') {
        return None;
    }
    let inner = &text[1..text.len() - 1];
    let mut escaped = false;
    for c in inner.chars() {
        match c {
            '\\' if !escaped => escaped = true,
            '{' | '|' if !escaped => return None,
            _ => escaped = false,
        }
    }
    Some(inner.to_string())
}

impl Rule for PreferStringTemplate {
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
        for expr in file.syntax().descendants().filter(|n| n.kind() == K::BinaryExpr) {
            let parts: Vec<SyntaxElement> =
                expr.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
            let operators: Vec<_> = parts.iter().skip(1).step_by(2).collect();
            if operators.is_empty()
                || !operators.iter().all(|o| o.as_token().is_some_and(|t| t.text() == "&&"))
                || !starts_outer_source(&expr, false)
            {
                continue;
            }
            let operands: Vec<&SyntaxElement> = parts.iter().step_by(2).collect();
            if !operands.iter().any(|o| literal(o).is_some()) {
                continue;
            }
            let mut inner = String::new();
            for o in &operands {
                match literal(o) {
                    Some(raw) => {
                        let delimiter = &raw[..1];
                        let mut value = raw[1..raw.len() - 1].replace(&delimiter.repeat(2), delimiter);
                        if delimiter == "'" {
                            // && ignores trailing blanks of text literals, a template keeps them
                            value.truncate(value.trim_end_matches(' ').len());
                        }
                        for c in value.chars() {
                            if matches!(c, '\\' | '|' | '{' | '}') {
                                inner.push('\\');
                            }
                            inner.push(c);
                        }
                    }
                    None => {
                        if let Some(plain) = plain_template(o) {
                            inner.push_str(&plain);
                            continue;
                        }
                        let text = match o {
                            rowan::NodeOrToken::Node(n) => concat_node(n),
                            rowan::NodeOrToken::Token(t) => t.text().to_string(),
                        };
                        inner.push_str(&format!("{{ {text} }}"));
                    }
                }
            }
            let first = operators[0].as_token().expect("token");
            let fix = Fix::safe(
                "Use a string template",
                vec![TextEdit::replace(node_span(&expr), format!("|{inner}|"))],
            );
            cx.report_with_fix(token_span(first), "Use string template instead of &&", fix);
        }
    }
}

declare_rule!(PreferStringTemplate);
