//! `prefer_insert_into_table`: `INSERT … INTO TABLE` instead of `APPEND`.

use crate::util::{direct_tokens, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_insert_into_table",
    title: "Prefer INSERT INTO TABLE",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `APPEND`; `INSERT … INTO TABLE` works with every table kind. \
                  `APPEND … SORTED BY` is fine. The fix rewrites `APPEND` and the last `TO`.",
    bad_example: "APPEND VALUE #( ) TO table.",
    good_example: "INSERT VALUE #( ) INTO TABLE table.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferInsertIntoTable {}

impl Rule for PreferInsertIntoTable {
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
        for stmt in file.statements() {
            if stmt.kind() != K::AppendStmt {
                continue;
            }
            let words: Vec<_> = direct_tokens(stmt.syntax())
                .filter(|t| t.kind() == K::Keyword)
                .collect();
            let sorted = words.windows(2).any(|w| {
                w[0].text().eq_ignore_ascii_case("SORTED") && w[1].text().eq_ignore_ascii_case("BY")
            });
            if sorted {
                continue;
            }
            let append = words.first().filter(|t| t.text().eq_ignore_ascii_case("APPEND"));
            let to = words.iter().rev().find(|t| t.text().eq_ignore_ascii_case("TO"));
            let fix = match (append, to) {
                (Some(append), Some(to)) if stmt.chain().is_none() => Some(Fix::safe(
                    "Use INSERT INTO TABLE",
                    vec![
                        TextEdit::replace(token_span(append), "INSERT"),
                        TextEdit::replace(token_span(to), "INTO TABLE"),
                    ],
                )),
                _ => None,
            };
            let span = statement_span(&stmt);
            let message = "Prefer INSERT INTO TABLE over APPEND";
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(PreferInsertIntoTable);
