//! `use_class_based_exceptions`: `METHODS … EXCEPTIONS`.

use crate::util::{direct_keyword, has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "use_class_based_exceptions",
    title: "Use class based exceptions",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports method definitions with classic exceptions (`EXCEPTIONS`); raise \
                  exception classes instead.",
    bad_example: "METHODS load_data EXCEPTIONS not_found.",
    good_example: "METHODS load_data RAISING cx_not_found.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UseClassBasedExceptions {}

impl Rule for UseClassBasedExceptions {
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
        for stmt in file.statements() {
            if !matches!(stmt.kind(), K::MethodsStmt | K::ClassMethodsStmt) {
                continue;
            }
            if let Some(t) = direct_keyword(stmt.syntax(), "EXCEPTIONS") {
                cx.report(token_span(&t), "Use class based exceptions");
            }
        }
    }
}

declare_rule!(UseClassBasedExceptions);
