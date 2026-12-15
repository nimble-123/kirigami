//! `expand_macros`: macro calls.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "expand_macros",
    title: "Expand Macros",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports the first call of a macro in each file; write the statements out \
                  instead.",
    bad_example: "DEFINE _hello.\n  WRITE 'hello'.\nEND-OF-DEFINITION.\n\n_hello.",
    good_example: "WRITE 'hello'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExpandMacros {}

impl Rule for ExpandMacros {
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
        // abaplint offers one fix at a time per file and so reports one call
        if let Some(call) = file.statements().find(|s| s.kind() == K::MacroCallStmt) {
            cx.report(statement_span(&call), "Expand macro call");
        }
    }
}

declare_rule!(ExpandMacros);
