//! `check_transformation_exists`: `CALL TRANSFORMATION` of a
//! transformation that is not in the project.

use crate::util::{has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_transformation_exists",
    title: "Check transformation exists",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `CALL TRANSFORMATION` with a static name in the error namespace \
                  (`error_namespace`) for which the project has no transformation (XSLT).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckTransformationExists {}

impl Rule for CheckTransformationExists {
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
        for stmt in file.statements().filter(|s| s.kind() == K::CallTransformationStmt) {
            let name = stmt
                .syntax()
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| !t.kind().is_trivia())
                .nth(2)
                .filter(|t| t.kind() == K::Ident);
            let Some(name) = name else { continue };
            let text = name.text();
            if cx.settings.error_namespace.contains(text) && cx.registry.find("XSLT", text).is_none() {
                cx.report(token_span(&name), format!("Transformation \"{text}\" not found"));
            }
        }
    }
}

declare_rule!(CheckTransformationExists);
