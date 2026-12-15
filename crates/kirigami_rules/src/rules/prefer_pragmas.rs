//! `prefer_pragmas`: pragmas instead of pseudo comments.

use crate::util::{OpaqueKind, opaque_tokens};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_pragmas",
    title: "prefer pragmas over pseudo comments",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports pseudo comments (`\"#EC …`) that have a pragma; the list of pairs \
                  is the option `check`.",
    bad_example: "MESSAGE w125(zbar) WITH c_foo INTO message. \"#EC NEEDED",
    good_example: "MESSAGE w125(zbar) WITH c_foo INTO message ##NEEDED.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check",
        description: "Pairs of `pseudo` comment and `pragma`.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub pseudo: String,
    pub pragma: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferPragmas {
    pub check: Vec<Pair>,
}

impl Default for PreferPragmas {
    fn default() -> PreferPragmas {
        let pair = |pseudo: &str, pragma: &str| Pair {
            pseudo: pseudo.into(),
            pragma: pragma.into(),
        };
        PreferPragmas {
            check: vec![
                pair("#EC CI_SUBRC", "SUBRC_OK"),
                pair("#EC NEEDED", "NEEDED"),
                pair("#EC NOTEXT", "NO_TEXT"),
                pair("#EC NO_HANDLER", "NO_HANDLER"),
            ],
        }
    }
}

impl Rule for PreferPragmas {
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
        let mut comments: Vec<(u32, String)> = Vec::new();
        for e in file.syntax().descendants_with_tokens() {
            let Some(t) = e.into_token() else { continue };
            let start = u32::from(t.text_range().start());
            if t.kind().is_comment() {
                comments.push((start, t.text().to_string()));
            } else if t.kind() == K::Opaque && t.parent().is_some_and(|p| p.kind() == K::DefineBlock) {
                for (s, len, kind) in opaque_tokens(t.text()) {
                    if kind == OpaqueKind::Comment {
                        comments.push((start + s as u32, t.text()[s..s + len].to_string()));
                    }
                }
            }
        }
        for (start, text) in comments {
            let upper = text.to_ascii_uppercase();
            if !upper.contains("#EC") {
                continue;
            }
            for pair in &self.check {
                if upper.contains(&pair.pseudo.to_ascii_uppercase()) {
                    cx.report(
                        Span::new(start, start + text.len() as u32),
                        format!("Prefer pragma {}", pair.pragma),
                    );
                }
            }
        }
    }
}

declare_rule!(PreferPragmas);
