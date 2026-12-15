//! `delete_index_in_loop`: `DELETE itab INDEX sy-tabix` in a loop over itab.

use crate::util::{StreamItem, concat_node, statement_span, statement_stream};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "delete_index_in_loop",
    title: "DELETE INDEX sy-tabix inside a LOOP over the same table",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `DELETE itab INDEX sy-tabix` inside `LOOP AT itab`: `READ TABLE`, \
                  `APPEND`, `INSERT`, a nested loop and method calls all set `sy-tabix`, then \
                  the wrong row goes. Directly after `READ TABLE itab` it is fine. Use `DELETE \
                  itab WHERE …`.",
    bad_example: "LOOP AT tab INTO row.\n  IF row-flag = abap_true.\n    DELETE tab INDEX sy-tabix.\n  ENDIF.\nENDLOOP.",
    good_example: "DELETE tab WHERE flag = abap_true.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeleteIndexInLoop {}

fn upper(node: &SyntaxNode) -> String {
    concat_node(node).to_ascii_uppercase()
}

/// The node after the direct keyword `word`.
fn after_keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxNode> {
    let mut seen = false;
    for e in node.children_with_tokens() {
        if e.kind().is_trivia() {
            continue;
        }
        if seen {
            return e.into_node();
        }
        seen = e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word));
    }
    None
}

/// The table of `DELETE itab … INDEX sy-tabix`, as written.
fn deleted_table(stmt: &Statement) -> Option<SyntaxNode> {
    let node = stmt.syntax();
    if stmt.kind() != K::DeleteInternalStmt || !after_keyword(node, "INDEX").is_some_and(|n| upper(&n) == "SY-TABIX") {
        return None;
    }
    // DELETE TABLE and DELETE ADJACENT DUPLICATES have a keyword first
    let second = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).nth(1)?;
    second.into_node()
}

fn is_procedure_start(kind: K) -> bool {
    matches!(kind, K::MethodStmt | K::FormStmt | K::FunctionStmt | K::ModuleStmt)
}

impl Rule for DeleteIndexInLoop {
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
        let items: Vec<Option<Statement>> = statement_stream(file.syntax())
            .into_iter()
            .map(|i| match i {
                StreamItem::Comment(_) => None,
                StreamItem::Statement(n) => Statement::cast(n),
            })
            .collect();
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let Some(stmt) = item else { continue };
            let Some(target) = deleted_table(stmt) else { continue };
            let table = upper(&target);
            // directly after READ TABLE of the same table, sy-tabix is its row
            let previous = items[..i].iter().rev().flatten().next();
            if previous.is_some_and(|p| {
                p.kind() == K::ReadTableStmt && after_keyword(p.syntax(), "TABLE").is_some_and(|n| upper(&n) == table)
            }) {
                continue;
            }
            let mut depth = 0;
            let mut tables = Vec::new();
            for s in items[..i].iter().rev().flatten() {
                match s.kind() {
                    K::EndLoopStmt => depth += 1,
                    K::LoopStmt if depth == 0 => {
                        if let Some(source) = after_keyword(s.syntax(), "AT") {
                            tables.push(upper(&source));
                        }
                    }
                    K::LoopStmt => depth -= 1,
                    kind if is_procedure_start(kind) => break,
                    _ => {}
                }
            }
            if !tables.contains(&table) {
                continue;
            }
            out.push((
                statement_span(stmt),
                format!(
                    "DELETE {} INDEX sy-tabix inside LOOP AT the same table, sy-tabix might not be the loop's current row",
                    concat_node(&target)
                ),
            ));
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(DeleteIndexInLoop);
