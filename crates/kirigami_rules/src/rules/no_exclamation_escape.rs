//! `no_exclamation_escape`: `!` before identifiers that are not keywords.

use crate::keywords::is_keyword;
use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_exclamation_escape",
    title: "No exclamation escape",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `!` before an identifier that is no ABAP keyword, where the escape \
                  is not needed; the fix removes it.",
    bad_example: "METHODS foo IMPORTING !bar TYPE i.",
    good_example: "METHODS foo IMPORTING bar TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoExclamationEscape {}

impl Rule for NoExclamationEscape {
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
        for token in file.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
            if token.kind() != K::Ident {
                continue;
            }
            let Some(rest) = token.text().strip_prefix('!') else { continue };
            if is_keyword(&rest.to_ascii_uppercase()) {
                continue;
            }
            out.push((token_span(&token), rest.to_string()));
        }
        for (span, rest) in out {
            cx.report_with_fix(
                span,
                "Do not use exclamation mark to escape identifiers",
                Fix::safe("Remove the exclamation mark", vec![TextEdit::replace(span, rest)]),
            );
        }
    }
}

declare_rule!(NoExclamationEscape);
