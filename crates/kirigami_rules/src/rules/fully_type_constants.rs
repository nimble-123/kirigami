//! `fully_type_constants`: constants, data and types without a type.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "fully_type_constants",
    title: "Fully type constants",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CONSTANTS`, and by default `DATA` and `TYPES`, without `TYPE` or \
                  `LIKE`: implicit typing is not allowed.",
    bad_example: "CONSTANTS foo VALUE 'a'.",
    good_example: "CONSTANTS foo TYPE c LENGTH 1 VALUE 'a'.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "check_data", description: "Check `DATA` too (default on)." },
        OptionDoc { name: "check_types", description: "Check `TYPES` too (default on)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FullyTypeConstants {
    pub check_data: bool,
    pub check_types: bool,
}

impl Default for FullyTypeConstants {
    fn default() -> FullyTypeConstants {
        FullyTypeConstants { check_data: true, check_types: true }
    }
}

/// The declaration's direct tokens without trivia.
fn words(decl: &SyntaxNode) -> Vec<SyntaxToken> {
    decl.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn is_keyword(t: Option<&SyntaxToken>, word: &str) -> bool {
    t.is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

impl Rule for FullyTypeConstants {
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
        let mut in_enum = false;
        let mut found = Vec::new();
        for stmt in file.statements() {
            let kind = stmt.kind();
            let what = match kind {
                K::ConstantsStmt => "constant",
                K::DataStmt if self.check_data => "data",
                K::TypesStmt => "type",
                _ => continue,
            };
            let Some(decl) = stmt.syntax().children().find(|n| n.kind() == K::Declaration) else {
                continue;
            };
            let words = words(&decl);
            let begin = is_keyword(words.first(), "BEGIN") && is_keyword(words.get(1), "OF");
            let end = is_keyword(words.first(), "END") && is_keyword(words.get(1), "OF");
            if begin || end {
                if kind == K::TypesStmt && is_keyword(words.get(2), "ENUM") {
                    in_enum = begin;
                }
                continue;
            }
            if kind == K::TypesStmt && (in_enum || !self.check_types) {
                continue;
            }
            let typed = words.iter().any(|t| {
                t.kind() == K::Keyword
                    && (t.text().eq_ignore_ascii_case("TYPE") || t.text().eq_ignore_ascii_case("LIKE"))
            });
            let mut token = None;
            if typed && kind != K::TypesStmt {
                // abaplint does not count `TYPE STRUCTURE FOR`, `TYPE RESPONSE FOR`,
                // `TYPE REQUEST FOR` and LOB handles as typing of data.
                if let Some(spec) = decl.children().find(|n| n.kind() == K::TypeSpec) {
                    let keywords: Vec<String> = spec
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| t.kind() == K::Keyword)
                        .map(|t| t.text().to_ascii_uppercase())
                        .collect();
                    let starts = |a: &str| {
                        keywords.first().is_some_and(|k| k == a) && keywords.get(1).is_some_and(|k| k == "FOR")
                    };
                    let lob = keywords.windows(2).any(|w| {
                        matches!(w[0].as_str(), "LOCATOR" | "READER" | "WRITER" | "HANDLE") && w[1] == "FOR"
                    });
                    if starts("RESPONSE")
                        || starts("REQUEST")
                        || starts("STRUCTURE") && keywords.get(2).is_some_and(|k| k == "HIERARCHY")
                    {
                        token = spec
                            .descendants_with_tokens()
                            .filter_map(|e| e.into_token())
                            .find(|t| t.kind() == K::Ident);
                    } else if !(starts("STRUCTURE") || lob) {
                        continue;
                    }
                }
            } else if typed {
                continue;
            }
            if let Some(name) = token.as_ref().or_else(|| words.iter().find(|t| t.kind() == K::Ident)) {
                found.push((token_span(name), what));
            }
        }
        for (span, what) in found {
            cx.report(span, format!("Fully type {what} definition, no implicit typing"));
        }
    }
}

declare_rule!(FullyTypeConstants);
