//! `unreachable_code`: statements after `RETURN`, `EXIT`, `CONTINUE`,
//! `RAISE`, `LEAVE` or `SUBMIT` in the same block.

use crate::util::{concat_upper, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unreachable_code",
    title: "Unreachable code",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports the first statement after RETURN, EXIT, CONTINUE, RAISE EXCEPTION \
                  (not RESUMABLE), RAISE, LEAVE (without AND RETURN or TO LIST-PROCESSING) or SUBMIT (without \
                  AND RETURN), unless a new branch or the end of a block or loop follows.",
    bad_example: "RETURN.\nWRITE 'hello'.",
    good_example: "WRITE 'hello'.\nRETURN.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnreachableCode {}

/// Statements after which code is reachable again.
fn is_structure(kind: K) -> bool {
    matches!(
        kind,
        K::EndIfStmt
            | K::ElseStmt
            | K::ElseIfStmt
            | K::EndTryStmt
            | K::EndMethodStmt
            | K::EndModuleStmt
            | K::EndFormStmt
            | K::EndTestSeamStmt
            | K::EndAtStmt
            | K::AtSelectionScreenStmt
            | K::EndFunctionStmt
            | K::EndCaseStmt
            | K::CleanupStmt
            | K::WhenStmt
            | K::WhenOthersStmt
            | K::WhenTypeStmt
            | K::CatchStmt
            | K::EndLoopStmt
            | K::EndDoStmt
            | K::EndWhileStmt
            | K::EndSelectStmt
            | K::EndWithStmt
            | K::EndProvideStmt
    )
}

fn is_exit(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::ReturnStmt | K::ContinueStmt | K::ExitStmt => true,
        // a resumable exception may continue after the statement
        K::RaiseStmt | K::RaiseExceptionStmt => !concat_upper(stmt).starts_with("RAISE RESUMABLE"),
        K::SubmitStmt => !concat_upper(stmt).contains("AND RETURN"),
        K::LeaveStmt => {
            let words = concat_upper(stmt);
            !words.contains("AND RETURN") && !words.contains(" TO LIST-PROCESSING")
        }
        _ => false,
    }
}

impl Rule for UnreachableCode {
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
        let mut exit = false;
        for stmt in file.statements() {
            let kind = stmt.kind();
            if kind == K::EmptyStmt {
                continue;
            }
            if is_structure(kind) {
                exit = false;
                continue;
            }
            if exit {
                cx.report(statement_span(&stmt), "Unreachable code");
                exit = false;
                continue;
            }
            exit = is_exit(&stmt);
        }
    }
}

declare_rule!(UnreachableCode);
