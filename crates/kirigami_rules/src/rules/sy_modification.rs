//! `sy_modification`: writes to system fields.

use crate::util::{concat_node, token_span, write_targets};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sy_modification",
    title: "Modification of SY fields",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports statements that change system fields (`sy-…`), which ABAP Cloud \
                  forbids. Changes of `sy-tvar*` are allowed. Interfaces are not checked.",
    bad_example: "sy-uname = 2.\nsy = sy.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SyModification {}

impl Rule for SyModification {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.statements() {
            for target in write_targets(&stmt) {
                if target.kind() != K::PathExpr {
                    continue;
                }
                let mut tokens = target
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !t.kind().is_trivia());
                let Some(first) = tokens.next() else { continue };
                let field = first.kind() == K::Ident && first.text().eq_ignore_ascii_case("sy");
                let next_ok = tokens.next().is_none_or(|t| t.kind() == K::Dash);
                if field && next_ok && !concat_node(&target).to_uppercase().starts_with("SY-TVAR") {
                    out.push(token_span(&first));
                }
            }
        }
        for span in out {
            cx.report(span, "Modification of SY field");
        }
    }
}

declare_rule!(SyModification);
