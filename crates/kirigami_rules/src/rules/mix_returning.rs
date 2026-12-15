//! `mix_returning`: methods with `RETURNING` and `EXPORTING` or
//! `CHANGING`.

use crate::util::{first_token_span, has_direct_keyword, has_syntax_errors};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "mix_returning",
    title: "Mix of returning and exporting",
    group: Group::Syntax,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports method definitions with `RETURNING` and also `EXPORTING` or \
                  `CHANGING` parameters.",
    bad_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS\n      foobar\n        EXPORTING foo TYPE i\n        RETURNING VALUE(rv_string) TYPE string.\nENDCLASS.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MixReturning {}

impl Rule for MixReturning {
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
        for stmt in file
            .statements()
            .filter(|s| matches!(s.kind(), K::MethodsStmt | K::ClassMethodsStmt))
        {
            if has_direct_keyword(&stmt, "RETURNING")
                && (has_direct_keyword(&stmt, "EXPORTING") || has_direct_keyword(&stmt, "CHANGING"))
            {
                cx.report(
                    first_token_span(&stmt),
                    "Don't mix RETURNING and EXPORTING/CHANGING parameters in a single method.",
                );
            }
        }
    }
}

declare_rule!(MixReturning);
