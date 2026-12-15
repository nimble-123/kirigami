//! `no_macros`: macro definitions.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_macros",
    title: "No macros",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports macro definitions (`DEFINE`).",
    bad_example: "DEFINE _hello.\n  WRITE 'hello'.\nEND-OF-DEFINITION.\n_hello.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoMacros {}

impl Rule for NoMacros {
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
        let spans: Vec<_> =
            file.statements().filter(|s| s.kind() == K::DefineStmt).map(|s| statement_span(&s)).collect();
        for span in spans {
            cx.report(span, "Do not define macros");
        }
    }
}

declare_rule!(NoMacros);
