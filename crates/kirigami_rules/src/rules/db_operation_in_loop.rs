//! `db_operation_in_loop`: database operations inside loops.

use crate::util::{is_plain_modify_from, outermost, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "db_operation_in_loop",
    title: "Database operation in loop",
    group: Group::Performance,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Database operations in LOOP, DO and WHILE: each run of the loop is a round trip \
                  to the database. One finding per outermost loop of each kind.",
    bad_example: "LOOP AT lt_bukrs INTO lv_bukrs.\n  SELECT * FROM t001 INTO TABLE @DATA(lt_t001) WHERE bukrs = @lv_bukrs.\nENDLOOP.",
    good_example: "SELECT * FROM t001 INTO TABLE @DATA(lt_t001) FOR ALL ENTRIES IN @lt_bukrs WHERE bukrs = @lt_bukrs-table_line.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DbOperationInLoop {}

/// `SELECT … ENDSELECT`: the opening statement of a select block.
fn is_select_loop(stmt: &SyntaxNode) -> bool {
    stmt.parent()
        .is_some_and(|p| p.kind() == K::SelectBlock && p.first_child().as_ref() == Some(stmt))
}

/// Whether the block is abaplint's structure of the kind: `LOOP AT`
/// (not `LOOP AT SCREEN` or `LOOP.`), `DO`, `WHILE`.
fn is_loop(block: &SyntaxNode) -> bool {
    if block.kind() != K::LoopBlock {
        return true;
    }
    block
        .first_child()
        .and_then(Statement::cast)
        .is_some_and(|s| s.syntax().kind() == K::LoopStmt && s.tokens().get(1).is_some_and(|t| t.text().eq_ignore_ascii_case("AT")))
}

impl Rule for DbOperationInLoop {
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
        let root = file.syntax();
        for kind in [K::LoopBlock, K::DoBlock, K::WhileBlock] {
            for block in outermost(root, kind).into_iter().filter(is_loop) {
                let statements: Vec<SyntaxNode> = block.descendants().filter(|n| n.kind().is_statement()).collect();
                // abaplint looks for each kind in turn: SELECT, SELECT loop, INSERT, …
                let found = statements
                    .iter()
                    .find(|s| s.kind() == K::SelectStmt && !is_select_loop(s))
                    .or_else(|| statements.iter().find(|s| s.kind() == K::SelectStmt))
                    .or_else(|| {
                        [K::InsertDatabaseStmt, K::DeleteDatabaseStmt, K::UpdateDatabaseStmt, K::ModifyDatabaseStmt]
                            .iter()
                            .find_map(|k| {
                                statements
                                    .iter()
                                    .find(|s| s.kind() == *k || (*k == K::ModifyDatabaseStmt && is_plain_modify_from(s)))
                            })
                    });
                if let Some(stmt) = found.cloned().and_then(Statement::cast) {
                    cx.report(statement_span(&stmt), "Database operation in loop");
                }
            }
        }
    }
}

declare_rule!(DbOperationInLoop);
