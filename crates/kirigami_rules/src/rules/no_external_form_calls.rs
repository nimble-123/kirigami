//! `no_external_form_calls`: `PERFORM` of a form in another program.

use crate::util::{has_syntax_errors, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_external_form_calls",
    title: "No external FORM calls",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `PERFORM form(program)` and `PERFORM form IN PROGRAM program`.",
    bad_example: "PERFORM foo IN PROGRAM bar.\nPERFORM foo(bar).",
    good_example: "PERFORM foo.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoExternalFormCalls {}

impl Rule for NoExternalFormCalls {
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
        if has_syntax_errors(cx) {
            return;
        }
        let spans: Vec<_> = file
            .statements()
            .filter(|s| s.kind() == K::PerformStmt)
            .filter(|s| {
                let direct: Vec<_> = s
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !t.kind().is_trivia())
                    .collect();
                // `form(program)`: the parenthesis right after the form name
                let include = direct.get(2).is_some_and(|t| t.kind() == K::LParen)
                    && direct[1].kind() == K::Ident;
                include
                    || direct
                        .iter()
                        .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("PROGRAM"))
            })
            .map(|s| statement_span(&s))
            .collect();
        for span in spans {
            cx.report(span, "No external FORM calls");
        }
    }
}

declare_rule!(NoExternalFormCalls);
