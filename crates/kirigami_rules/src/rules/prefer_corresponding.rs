//! `prefer_corresponding`: `CORRESPONDING #( )` instead of
//! `MOVE-CORRESPONDING`.

use crate::util::{direct_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_corresponding",
    title: "Prefer corresponding to MOVE-CORRESPONDING",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports the plain `MOVE-CORRESPONDING a TO b.`; write \
                  `b = CORRESPONDING #( BASE ( b ) a ).` instead. The forms with `EXACT`, \
                  `EXPANDING NESTED TABLES` or `KEEPING TARGET LINES` are fine.",
    bad_example: "MOVE-CORRESPONDING foo TO bar.",
    good_example: "bar = CORRESPONDING #( BASE ( bar ) foo ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferCorresponding {}

impl Rule for PreferCorresponding {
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
        for stmt in file.statements() {
            if stmt.kind() != K::MoveCorrespondingStmt {
                continue;
            }
            let keywords = direct_tokens(stmt.syntax())
                .filter(|t| t.kind() == K::Keyword)
                .count();
            if keywords == 2 {
                cx.report(
                    statement_span(&stmt),
                    "Use CORRESPONDING type( ... ) instead of MOVE-CORRESPONDING",
                );
            }
        }
    }
}

declare_rule!(PreferCorresponding);
