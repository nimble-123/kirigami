//! `sy_tabix_after_read`: `sy-tabix` read after `READ TABLE` before
//! `sy-subrc` is checked.

use crate::util::{StreamItem, concat_tokens, ends_loop, starts_loop, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::builtin;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "sy_tabix_after_read",
    title: "sy-tabix read after READ TABLE without a sy-subrc check",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the first statement after `READ TABLE` that reads `sy-tabix` when no \
                  statement in between mentions `sy-subrc` or checks the target with `IS \
                  ASSIGNED`, `IS BOUND` or `IS INITIAL`: when nothing was found, `sy-tabix` is \
                  no row index. The statements are followed in order into `IF` and `CASE` \
                  blocks; other branches of the block are skipped. `READ TABLE … BINARY \
                  SEARCH`, `INSERT … INDEX sy-tabix` and reads after statements that change \
                  `sy-tabix` or leave the path (table statements, loops, calls, `RETURN`, `EXIT`, \
                  `CONTINUE`, `CHECK`, `RAISE`, the end of the procedure) are not reported.",
    bad_example: "READ TABLE lt_rows WITH KEY selected = abap_true TRANSPORTING NO FIELDS.\nlv_index = sy-tabix.",
    good_example: "READ TABLE lt_rows WITH KEY selected = abap_true TRANSPORTING NO FIELDS.\nIF sy-subrc = 0.\n  lv_index = sy-tabix.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str =
    "sy-tabix read after READ TABLE without a sy-subrc check, it is no row index when nothing was found";

static SY_TABIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^\w-])SY-TABIX($|[^\w-])").unwrap());
static SY_SUBRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^\w-])SY-SUBRC($|[^\w-])").unwrap());

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SyTabixAfterRead {}

struct Item {
    stmt: Statement,
    concat: String,
}

/// `READ TABLE … WHERE`, which abaplint does not parse.
fn is_read_where(stmt: &Statement) -> bool {
    stmt.kind() == K::ReadTableStmt && crate::util::has_direct_keyword(stmt, "WHERE")
}

fn is_procedure_boundary(kind: K) -> bool {
    matches!(
        kind,
        K::MethodStmt
            | K::FormStmt
            | K::FunctionStmt
            | K::ModuleStmt
            | K::EndMethodStmt
            | K::EndFormStmt
            | K::EndFunctionStmt
            | K::EndModuleStmt
    )
}

/// The index of the statement closing the block, `None` at the end of the
/// procedure.
fn find_closing(index: usize, items: &[Item], open: &[K], close: K) -> Option<usize> {
    let mut depth = 0;
    for (i, item) in items.iter().enumerate().skip(index + 1) {
        let kind = item.stmt.kind();
        if is_procedure_boundary(kind) {
            return None;
        } else if open.contains(&kind) {
            depth += 1;
        } else if kind == close {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

/// The work area, field symbol or reference of the `READ`, upper case.
fn target_name(stmt: &Statement) -> Option<String> {
    let parts: Vec<_> = stmt.syntax().children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    for (i, part) in parts.iter().enumerate() {
        let Some(t) = part.as_token() else { continue };
        if !matches!(t.text().to_ascii_uppercase().as_str(), "INTO" | "ASSIGNING") {
            continue;
        }
        let node = parts.get(i + 1)?.as_node()?;
        let text: String = node.text().to_string().to_ascii_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
        for prefix in ["DATA(", "FINAL(", "FIELD-SYMBOL("] {
            if let Some(rest) = text.strip_prefix(prefix).and_then(|r| r.strip_suffix(')')) {
                return Some(rest.to_string());
            }
        }
        return Some(text);
    }
    None
}

fn checks_target(concat: &str, target: &str) -> bool {
    // `(^|[^\w-])<target> IS (NOT )?(ASSIGNED|BOUND|INITIAL)`
    if target.is_empty() {
        return false;
    }
    concat.match_indices(target).any(|(at, _)| {
        let before = concat[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            return false;
        }
        let Some(rest) = concat[at + target.len()..].strip_prefix(" IS ") else {
            return false;
        };
        let rest = rest.strip_prefix("NOT ").unwrap_or(rest);
        ["ASSIGNED", "BOUND", "INITIAL"].iter().any(|w| rest.starts_with(w))
    })
}

fn assignment_target(stmt: &Statement) -> Option<String> {
    let nodes: Vec<_> = stmt.syntax().children().collect();
    let target = match stmt.kind() {
        K::AssignmentStmt => nodes.first(),
        K::MoveStmt => nodes.last(),
        _ => None,
    }?;
    Some(target.text().to_string().to_ascii_uppercase())
}

fn writes_tabix(stmt: &Statement) -> bool {
    assignment_target(stmt).as_deref() == Some("SY-TABIX")
}

/// A call of a method that is not a built-in function, or `NEW`.
fn calls_method(stmt: &Statement) -> bool {
    for node in stmt.syntax().descendants() {
        match node.kind() {
            K::ConstructorExpr
                if node
                    .first_token()
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("NEW")) =>
            {
                return true;
            }
            K::PathExpr => {
                let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                for (i, part) in parts.iter().enumerate() {
                    if part.kind() == K::ArgList
                        && i > 0
                        && parts[i - 1].as_token().is_some_and(|t| !builtin::is_function(t.text()))
                    {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

fn ends_tracking(stmt: &Statement) -> bool {
    let kind = stmt.kind();
    if is_procedure_boundary(kind) || starts_loop(stmt) || ends_loop(stmt) {
        return true;
    }
    matches!(
        kind,
        K::ReadTableStmt
            | K::AppendStmt
            | K::InsertInternalStmt
            | K::ModifyInternalStmt
            | K::DeleteInternalStmt
            | K::CollectStmt
            | K::DescribeStmt
            | K::CallStmt
            | K::CallMethodStmt
            | K::CallFunctionStmt
            | K::PerformStmt
            | K::ReturnStmt
            | K::ExitStmt
            | K::ContinueStmt
            | K::CheckStmt
            | K::RaiseStmt
    ) || writes_tabix(stmt)
        || calls_method(stmt)
}

fn find_tabix_read(index: usize, items: &[Item]) -> Option<usize> {
    let target = target_name(&items[index].stmt);
    let mut i = index + 1;
    while i < items.len() {
        let item = &items[i];
        let kind = item.stmt.kind();
        let concat = &item.concat;
        if matches!(kind, K::UnknownStmt | K::MacroCallStmt) || is_read_where(&item.stmt) || SY_SUBRC.is_match(concat) {
            return None;
        }
        if target.as_deref().is_some_and(|t| checks_target(concat, t)) {
            return None;
        }
        let closing = match kind {
            K::ElseStmt | K::ElseIfStmt => Some(find_closing(i, items, &[K::IfStmt], K::EndIfStmt)),
            K::WhenStmt | K::WhenOthersStmt | K::WhenTypeStmt => {
                Some(find_closing(i, items, &[K::CaseStmt, K::CaseTypeStmt], K::EndCaseStmt))
            }
            K::CatchStmt | K::CleanupStmt => Some(find_closing(i, items, &[K::TryStmt], K::EndTryStmt)),
            _ => None,
        };
        if let Some(closing) = closing {
            i = closing.unwrap_or(items.len()) + 1;
            continue;
        }
        if SY_TABIX.is_match(concat) && !writes_tabix(&item.stmt) {
            return (kind != K::InsertInternalStmt).then_some(i);
        }
        if ends_tracking(&item.stmt) {
            return None;
        }
        i += 1;
    }
    None
}

impl Rule for SyTabixAfterRead {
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
        let items: Vec<Item> = cx.statement_stream(file)
            .iter()
            .cloned()
            .filter_map(|i| match i {
                StreamItem::Statement(n) => Statement::cast(n),
                StreamItem::Comment(_) => None,
            })
            .map(|stmt| Item {
                concat: concat_tokens(&stmt).to_ascii_uppercase(),
                stmt,
            })
            .collect();
        let mut found = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if item.stmt.kind() != K::ReadTableStmt
                || is_read_where(&item.stmt)
                || item.concat.contains(" BINARY SEARCH")
            {
                continue;
            }
            if let Some(at) = find_tabix_read(i, &items) {
                found.push(statement_span(&items[at].stmt));
            }
        }
        found.dedup();
        for span in found {
            cx.report(span, MESSAGE);
        }
    }
}

declare_rule!(SyTabixAfterRead);
