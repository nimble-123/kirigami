//! `call_transaction_authority_check`: `CALL TRANSACTION` without
//! `WITH AUTHORITY-CHECK`.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "call_transaction_authority_check",
    title: "Call Transaction Authority-Check",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CALL TRANSACTION` without `WITH AUTHORITY-CHECK`; not in ABAP \
                  Cloud, which has no `CALL TRANSACTION`.",
    bad_example: "CALL TRANSACTION 'FOO'.",
    good_example: "CALL TRANSACTION 'FOO' WITH AUTHORITY-CHECK.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CallTransactionAuthorityCheck {}

impl Rule for CallTransactionAuthorityCheck {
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
        if cx.settings.cloud || cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        for stmt in file.statements() {
            if stmt.kind() != K::CallTransactionStmt {
                continue;
            }
            let words: Vec<String> = stmt
                .syntax()
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| t.kind() == K::Keyword)
                .map(|t| t.text().to_ascii_uppercase())
                .collect();
            let checked = words.windows(2).any(|w| w[0] == "WITH" && w[1] == "AUTHORITY-CHECK");
            if !checked {
                cx.report(statement_span(&stmt), "Add an authority check to CALL TRANSACTION");
            }
        }
    }
}

declare_rule!(CallTransactionAuthorityCheck);
