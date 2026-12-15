//! `unnecessary_continue`: `CONTINUE` as the last statement of a loop
//! body.

use crate::util::{delete_statement, has_syntax_errors, node_span, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unnecessary_continue",
    title: "Unnecessary CONTINUE",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports a `CONTINUE` right before `ENDLOOP`, `ENDDO`, `ENDWHILE`, `ENDSELECT`, \
                  `ENDWITH` or `ENDPROVIDE`, also one that ends a branch of an `IF` or `CASE` \
                  that is itself the last statement of the loop body. A `CONTINUE` inside \
                  `TRY`, `AT` or another block is left alone. The fix removes it.",
    bad_example: "LOOP AT lt_rows INTO DATA(ls_row).\n  IF ls_row IS INITIAL.\n    CONTINUE.\n  ENDIF.\n  WRITE ls_row.\n  CONTINUE.\nENDLOOP.",
    good_example: "LOOP AT lt_rows INTO DATA(ls_row).\n  IF ls_row IS INITIAL.\n    CONTINUE.\n  ENDIF.\n  WRITE ls_row.\nENDLOOP.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryContinue {}

/// Whether nothing runs between the node and the end of the loop around it.
fn ends_loop_body(node: &SyntaxNode) -> bool {
    let mut current = node.clone();
    while let Some(parent) = current.parent() {
        let children: Vec<SyntaxNode> = parent.children().collect();
        match parent.kind() {
            K::Body => {
                if children.last() != Some(&current) {
                    return false;
                }
            }
            K::IfBlock | K::ElseIfClause | K::ElseClause => {}
            K::CaseBlock | K::WhenClause => {
                let typed = parent
                    .children()
                    .any(|c| matches!(c.kind(), K::CaseTypeStmt | K::WhenTypeStmt));
                if typed {
                    return false;
                }
            }
            K::LoopBlock | K::DoBlock | K::WhileBlock | K::SelectBlock | K::WithBlock | K::ProvideBlock => {
                return children.len() >= 2 && children[children.len() - 2] == current;
            }
            _ => return false,
        }
        current = parent;
    }
    false
}

impl Rule for UnnecessaryContinue {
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
        for node in file.syntax().descendants().filter(|n| n.kind() == K::ContinueStmt) {
            // a chain part is no statement of the body of its own
            if node.parent().is_some_and(|p| p.kind() == K::ChainStmt) || !ends_loop_body(&node) {
                continue;
            }
            if let Some(stmt) = Statement::cast(node.clone()) {
                out.push((statement_span(&stmt), node_span(&node)));
            }
        }
        for (span, whole) in out {
            let edit = delete_statement(cx.text(), whole);
            cx.report_with_fix(
                span,
                "Unnecessary CONTINUE, the last statement of the loop body",
                Fix::safe("Remove CONTINUE", vec![edit]),
            );
        }
    }
}

declare_rule!(UnnecessaryContinue);
