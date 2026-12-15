//! `unnecessary_loop_guard`: `IF itab IS [NOT] INITIAL` around
//! `LOOP AT itab`.

use crate::util::{concat_node, delete_statement, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "unnecessary_loop_guard",
    title: "Unnecessary loop guard",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `IF itab IS [NOT] INITIAL` whose only content is `LOOP AT itab`; \
                  the loop does nothing for an empty table. The fix removes `IF` and `ENDIF`.",
    bad_example: "IF lt_items IS NOT INITIAL.\n  LOOP AT lt_items INTO DATA(item).\n  ENDLOOP.\nENDIF.",
    good_example: "LOOP AT lt_items INTO DATA(item).\nENDLOOP.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryLoopGuard {}

static INITIAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)\s+IS\s+(?:NOT\s+)?INITIAL\s*$").expect("valid"));

impl Rule for UnnecessaryLoopGuard {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        let text = cx.text();
        for block in file.syntax().descendants().filter(|n| n.kind() == K::IfBlock) {
            if block
                .children()
                .any(|n| matches!(n.kind(), K::ElseIfClause | K::ElseClause))
            {
                continue;
            }
            let Some(if_stmt) = block.children().find_map(Statement::cast).filter(|s| s.kind() == K::IfStmt)
            else {
                continue;
            };
            let Some(cond) = if_stmt.syntax().children().next().filter(|c| c.kind() == K::ComparisonExpr)
            else {
                continue;
            };
            let concat = concat_node(&cond).to_ascii_uppercase();
            let Some(table) = INITIAL.captures(&concat).map(|c| c[1].to_string()) else {
                continue;
            };
            let Some(body) = block.children().find(|n| n.kind() == K::Body) else { continue };
            let children: Vec<_> = body.children().collect();
            let [only] = children.as_slice() else { continue };
            if only.kind() != K::LoopBlock {
                continue;
            }
            let Some(loop_stmt) = only.children().find_map(Statement::cast).filter(|s| s.kind() == K::LoopStmt)
            else {
                continue;
            };
            // the table after AT
            let source = loop_stmt
                .syntax()
                .children()
                .find(|n| !n.kind().is_trivia());
            if source.is_none_or(|s| concat_node(&s).to_ascii_uppercase() != table) {
                continue;
            }
            let Some(endif) = block.children().filter_map(Statement::cast).find(|s| s.kind() == K::EndIfStmt)
            else {
                continue;
            };
            let span = statement_span(&if_stmt);
            let fix = Fix::safe(
                "Remove the IF",
                vec![delete_statement(text, span), delete_statement(text, statement_span(&endif))],
            );
            cx.report_with_fix(span, "Unnecessary IS [NOT] INITIAL check before LOOP AT", fix);
        }
    }
}

declare_rule!(UnnecessaryLoopGuard);
