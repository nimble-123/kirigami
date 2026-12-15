//! `omit_preceding_zeros`: integer literals with leading zeros.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "omit_preceding_zeros",
    title: "Omit preceding zeros",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports integer literals with leading zeros, such as `VALUE 01`; the fix \
                  removes them. Screen numbers of `CALL SCREEN` and `SET SCREEN` and offsets \
                  and lengths are left alone.",
    bad_example: "lv_a = 01.",
    good_example: "lv_a = 1.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OmitPrecedingZeros {}

fn prev_significant(token: &kirigami_parser::abap::SyntaxToken) -> Option<kirigami_parser::abap::SyntaxToken> {
    let mut t = token.prev_token();
    while let Some(p) = t {
        if !p.kind().is_trivia() {
            return Some(p);
        }
        t = p.prev_token();
    }
    None
}

impl Rule for OmitPrecedingZeros {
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
        for stmt in file.statements() {
            if matches!(stmt.kind(), K::CallScreenStmt | K::SetScreenStmt) {
                continue;
            }
            for token in stmt.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
                let (sign, text) = match token.text().strip_prefix('-') {
                    Some(rest) => ("-", rest),
                    None => ("", token.text()),
                };
                if token.kind() != K::Number
                    || text.len() < 2
                    || !text.starts_with('0')
                    || token.parent().is_some_and(|p| p.kind() == K::OffsetLength)
                    // a component like the key of `TEXT-001`
                    || prev_significant(&token).is_some_and(|t| t.kind() == K::Dash)
                {
                    continue;
                }
                let trimmed = text.trim_start_matches('0');
                // abaplint's fix would leave nothing of `00`
                let digits = if trimmed.is_empty() { "0" } else { trimmed };
                // abaplint's lexer splits off the sign
                let mut span = token_span(&token);
                span.start += sign.len() as u32;
                out.push((span, digits.to_string()));
            }
        }
        for (span, replacement) in out {
            cx.report_with_fix(
                span,
                "Omit preceding zeros",
                Fix::safe("Omit the zeros", vec![TextEdit::replace(span, replacement)]),
            );
        }
    }
}

declare_rule!(OmitPrecedingZeros);
