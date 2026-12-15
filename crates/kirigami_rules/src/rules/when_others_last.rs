//! `when_others_last`: `WHEN OTHERS` that is not the last branch of a
//! `CASE`.

use crate::util::{outermost, first_token_span, has_syntax_errors};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Block, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "when_others_last",
    title: "WHEN OTHERS last",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `WHEN OTHERS` that is not the last branch of a `CASE`.",
    bad_example: "CASE bar.\n  WHEN OTHERS.\n  WHEN 2.\nENDCASE.",
    good_example: "CASE bar.\n  WHEN 2.\n  WHEN OTHERS.\nENDCASE.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WhenOthersLast {}

impl Rule for WhenOthersLast {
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
        for block in outermost(file.syntax(), K::CaseBlock).into_iter().filter_map(Block::cast) {
            let whens: Vec<_> = block.clauses().filter(|c| c.kind() == K::WhenClause).collect();
            for clause in whens.iter().take(whens.len().saturating_sub(1)) {
                if let Some(opener) = clause.opener().filter(|o| o.kind() == K::WhenOthersStmt) {
                    let at = first_token_span(&opener);
                    cx.report(at, "WHEN OTHERS should be the last branch in a CASE statement.");
                }
            }
        }
    }
}

declare_rule!(WhenOthersLast);
