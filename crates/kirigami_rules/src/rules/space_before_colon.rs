//! `space_before_colon`: no blank before the colon of a chain.

use crate::util::{chain_colons, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "space_before_colon",
    title: "Space before colon",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Checks that there are no spaces in front of the colon of a chained \
                  statement; like abaplint, once for each part of the chain.",
    bad_example: "DATA : foo TYPE string.",
    good_example: "DATA: foo TYPE string.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpaceBeforeColon {}

impl Rule for SpaceBeforeColon {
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
        for (colon, parts) in chain_colons(file.syntax()) {
            let Some(blank) = colon.prev_token().filter(|t| t.kind() == K::Whitespace) else {
                continue;
            };
            // the token before is on the same line
            if blank.prev_token().is_none_or(|p| p.kind() == K::Newline || p.kind().is_comment()) {
                continue;
            }
            let span = Span::new(token_span(&blank).start, token_span(&colon).start);
            for _ in 0..parts {
                cx.report_with_fix(
                    span,
                    "Remove space before colon",
                    Fix::safe("Remove the space", vec![TextEdit::delete(span)]),
                );
            }
        }
    }
}

declare_rule!(SpaceBeforeColon);
