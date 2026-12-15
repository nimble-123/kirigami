//! `colon_missing_space`: a blank after the colon of a chain.

use crate::util::{chain_colons, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "colon_missing_space",
    title: "Colon missing space",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks for missing spaces after colons in chained statements.",
    bad_example: "WRITE:hello, world.",
    good_example: "WRITE: hello, world.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColonMissingSpace {}

impl Rule for ColonMissingSpace {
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
        // only the first part of a chain has its own token right after the colon
        for (colon, _) in chain_colons(file.syntax()) {
            let glued = colon
                .next_token()
                .is_some_and(|n| !n.kind().is_trivia() && !n.kind().is_comment());
            if !glued {
                continue;
            }
            let span = token_span(&colon);
            cx.report_with_fix(
                span,
                "Missing space after the colon",
                Fix::safe("Add a space", vec![TextEdit::insert(span.end, " ")]),
            );
        }
    }
}

declare_rule!(ColonMissingSpace);
