//! `forbidden_identifier`: identifiers matching configured patterns.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "forbidden_identifier",
    title: "Forbidden Identifier",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports identifiers that match one of the regular expressions in `check` \
                  (case-insensitive), for example JavaScript keywords for the transpiler.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check",
        description: "The forbidden identifiers as regular expressions.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenIdentifier {
    pub check: Vec<String>,
}

impl Rule for ForbiddenIdentifier {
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
        let checks: Vec<_> = self
            .check
            .iter()
            .filter_map(|c| RegexBuilder::new(c).case_insensitive(true).build().ok())
            .collect();
        if checks.is_empty() {
            return;
        }
        let mut out = Vec::new();
        for token in file.syntax().descendants_with_tokens().filter_map(|e| e.into_token()) {
            if token.kind() != K::Ident {
                continue;
            }
            for check in &checks {
                if check.is_match(token.text()) {
                    out.push((token_span(&token), format!("Identifer \"{}\" not allowed", token.text())));
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(ForbiddenIdentifier);
