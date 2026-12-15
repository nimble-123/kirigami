//! `prefer_xsdbool`: `xsdbool( )` instead of `boolc( )`.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_xsdbool",
    title: "Prefer xsdbool over boolc",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `boolc( )`, which returns a string; `xsdbool( )` returns \
                  `abap_bool`. The fix renames the call.",
    bad_example: "DATA(sdf) = boolc( 1 = 2 ).",
    good_example: "DATA(sdf) = xsdbool( 1 = 2 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferXsdbool {}

impl Rule for PreferXsdbool {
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
        for path in file.syntax().descendants().filter(|n| n.kind() == K::PathExpr) {
            let mut children = path.children_with_tokens().filter(|e| !e.kind().is_trivia());
            let (Some(first), Some(second)) = (children.next(), children.next()) else {
                continue;
            };
            let Some(name) = first.into_token().filter(|t| t.kind() == K::Ident) else {
                continue;
            };
            if !name.text().eq_ignore_ascii_case("boolc")
                || second.kind() != K::ArgList
                || !crate::util::starts_outer_source(&path, true)
            {
                continue;
            }
            let span = token_span(&name);
            cx.report_with_fix(
                span,
                "Prefer xsdbool over boolc",
                Fix::safe("Use xsdbool", vec![TextEdit::replace(span, "xsdbool")]),
            );
        }
    }
}

declare_rule!(PreferXsdbool);
