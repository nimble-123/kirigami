//! `type_form_parameters`: Type FORM parameters.

use crate::util::{has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "type_form_parameters",
    title: "Type FORM parameters",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `FORM` parameters without `TYPE` or `LIKE`; `STRUCTURE` does not count as a typing.",
    bad_example: "FORM foo USING bar.\nENDFORM.",
    good_example: "FORM foo USING bar TYPE string.\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TypeFormParameters {}

impl Rule for TypeFormParameters {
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
        if has_syntax_errors(cx) || cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.statements() {
            if stmt.kind() != K::FormStmt {
                continue;
            }
            for param in stmt.syntax().children().filter(|n| n.kind() == K::Parameter) {
                let typed = param.children_with_tokens().filter_map(|e| e.into_token()).any(|t| {
                    t.kind() == K::Keyword && (t.text().eq_ignore_ascii_case("TYPE") || t.text().eq_ignore_ascii_case("LIKE"))
                });
                if !typed && let Some(t) = param.first_token() {
                    out.push((token_span(&t), t.text().to_string()));
                }
            }
        }
        for (span, name) in out {
            cx.report(span, format!("Add TYPE for FORM parameter \"{name}\""));
        }
    }
}

declare_rule!(TypeFormParameters);
