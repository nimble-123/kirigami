//! `stale_subrc`: `sy-subrc` checked directly after a method call, which
//! does not set it.

use crate::util::{StreamItem, statement_span, statement_stream};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::builtin;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "stale_subrc",
    title: "sy-subrc checked after a method call",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `IF`, `CHECK`, `ASSERT` and `CASE` on `sy-subrc` directly after a method \
                  call without `EXCEPTIONS`: such a call does not set `sy-subrc`, so the check \
                  reads whatever the method's last statement left there. Reported after a \
                  standalone method call, `CALL METHOD` and an assignment that calls a method or \
                  uses `NEW`; calls of built-in functions only, calls with `EXCEPTIONS` or \
                  `EXCEPTION-TABLE` and all other statements are not reported.",
    bad_example: "lv_parent = read_parent( ).\nIF sy-subrc = 0.\n  WRITE lv_parent.\nENDIF.",
    good_example: "lv_parent = read_parent( ).\nIF lv_parent IS NOT INITIAL.\n  WRITE lv_parent.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str = "sy-subrc checked after a method call without EXCEPTIONS, the call does not set sy-subrc";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StaleSubrc {}

fn significant_tokens(node: &SyntaxNode) -> Vec<kirigami_parser::abap::SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn reads_subrc(stmt: &SyntaxNode) -> bool {
    stmt.descendants().filter(|n| n.kind() == K::PathExpr).any(|p| {
        let text: String = significant_tokens(&p).iter().map(|t| t.text().to_ascii_uppercase()).collect();
        text == "SY-SUBRC"
    })
}

fn has_classic_exceptions(stmt: &SyntaxNode) -> bool {
    significant_tokens(stmt).iter().any(|t| {
        let w = t.text().to_ascii_uppercase();
        w == "EXCEPTIONS" || w == "EXCEPTION-TABLE" || (w == "EXCEPTION" && t.kind() == K::Keyword)
    })
}

fn is_call_without_exceptions(stmt: &SyntaxNode) -> bool {
    match stmt.kind() {
        K::CallStmt | K::CallMethodStmt => !has_classic_exceptions(stmt),
        K::AssignmentStmt | K::MoveStmt => {
            if has_classic_exceptions(stmt) {
                return false;
            }
            if stmt.descendants().any(|n| {
                n.kind() == K::ConstructorExpr
                    && significant_tokens(&n).first().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"))
            }) {
                return true;
            }
            // every name directly in front of an argument list is a call
            for path in stmt.descendants().filter(|n| n.kind() == K::PathExpr) {
                let parts: Vec<_> = path.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                for (i, part) in parts.iter().enumerate() {
                    if part.kind() != K::ArgList || i == 0 {
                        continue;
                    }
                    let Some(name) = parts[i - 1].as_token() else { continue };
                    let selector = i >= 2 && parts[i - 2].as_token().is_some_and(|t| matches!(t.text(), "->" | "=>"));
                    if selector || !builtin::is_function(name.text()) {
                        return true;
                    }
                }
            }
            false
        }
        _ => false,
    }
}

impl Rule for StaleSubrc {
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
        let mut found = Vec::new();
        let mut previous: Option<SyntaxNode> = None;
        for item in statement_stream(file.syntax()) {
            let StreamItem::Statement(stmt) = item else { continue };
            if matches!(stmt.kind(), K::IfStmt | K::CheckStmt | K::AssertStmt | K::CaseStmt)
                && reads_subrc(&stmt)
                && previous.as_ref().is_some_and(is_call_without_exceptions)
                && let Some(s) = Statement::cast(stmt.clone())
            {
                found.push(statement_span(&s));
            }
            previous = Some(stmt);
        }
        for span in found {
            cx.report(span, MESSAGE);
        }
    }
}

declare_rule!(StaleSubrc);
