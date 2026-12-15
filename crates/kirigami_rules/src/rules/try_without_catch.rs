//! `try_without_catch`: TRY without CATCH.

use crate::util::{has_syntax_errors, token_span};
use kirigami_parser::abap::SyntaxNode;

/// The blocks of the kind that are in no block of the same kind.
fn outermost_any(root: &SyntaxNode, kind: K) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut walk = root.preorder();
    while let Some(event) = walk.next() {
        if let rowan::WalkEvent::Enter(n) = event
            && n.kind() == kind
        {
            out.push(n);
            walk.skip_subtree();
        }
    }
    out
}
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "try_without_catch",
    title: "TRY without CATCH",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `TRY` blocks with neither `CATCH` nor `CLEANUP`.",
    bad_example: "TRY.\n  WRITE 'hello world'.\nENDTRY.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TryWithoutCatch {}

impl Rule for TryWithoutCatch {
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
        let mut out = Vec::new();
        for block in outermost_any(file.syntax(), K::TryBlock) {
            let handled = block
                .children()
                .any(|c| matches!(c.kind(), K::CatchClause | K::CleanupClause));
            if !handled && let Some(t) = block.first_token() {
                out.push(token_span(&t));
            }
        }
        for span in out {
            cx.report(span, "A TRY block must have a corresponding CATCH or CLEANUP block.");
        }
    }
}

declare_rule!(TryWithoutCatch);
