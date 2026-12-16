//! `check_subrc`: statements that set `sy-subrc` without a check after them.

use crate::util::{StreamItem, concat_tokens, has_direct_keyword, is_plain_modify_from, statement_span, statement_stream};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_subrc",
    title: "Check sy-subrc",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports statements that set `sy-subrc` when the next statement does not \
                  check it: `OPEN DATASET`, `AUTHORITY-CHECK`, `SELECT`, database changes, \
                  `READ TABLE`, `ASSIGN`, `FIND` and calls with `EXCEPTIONS`. Checking \
                  `sy-dbcnt` after database statements, `IS ASSIGNED` after `ASSIGN`, `\"#EC \
                  CI_SUBRC` and a call of a method with SUBRC in its name count as a check. \
                  `SELECT SINGLE @abap_true`, `SELECT COUNT( * )`, `FIND … MATCH COUNT` and \
                  `INSERT … FROM TABLE` without `ACCEPTING DUPLICATE KEYS` are not reported. \
                  After `ELSE`, `WHEN`, `CATCH` and the like the check continues behind the \
                  block. The offered fix adds `##SUBRC_OK` and needs review.",
    bad_example: "",
    good_example: "",
    pragma: Some("SUBRC_OK"),
    pseudo_comment: Some("CI_SUBRC"),
    options: &[
        OptionDoc { name: "open_dataset", description: "Check `OPEN DATASET` (default on)." },
        OptionDoc { name: "authority_check", description: "Check `AUTHORITY-CHECK` (default on)." },
        OptionDoc { name: "select_single", description: "Check `SELECT SINGLE` (default on)." },
        OptionDoc { name: "select_table", description: "Check `SELECT … INTO TABLE` (default on)." },
        OptionDoc {
            name: "allow_select_at_method_end",
            description: "Allow `SELECT` when `ENDMETHOD` follows.",
        },
        OptionDoc { name: "update_database", description: "Check `UPDATE` (default on)." },
        OptionDoc { name: "insert_database", description: "Check `INSERT` (default on)." },
        OptionDoc { name: "modify_database", description: "Check `MODIFY` (default on)." },
        OptionDoc { name: "delete_database", description: "Check `DELETE` (default on)." },
        OptionDoc { name: "read_table", description: "Check `READ TABLE` (default on)." },
        OptionDoc { name: "assign", description: "Check `ASSIGN` (default on)." },
        OptionDoc { name: "find", description: "Check `FIND` (default on)." },
        OptionDoc {
            name: "call_function",
            description: "Check `CALL FUNCTION` with `EXCEPTIONS` other than 0 (default on).",
        },
        OptionDoc {
            name: "call_method",
            description: "Check method calls with `EXCEPTIONS` other than 0 (default on).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckSubrc {
    pub open_dataset: bool,
    pub authority_check: bool,
    pub select_single: bool,
    pub select_table: bool,
    pub allow_select_at_method_end: bool,
    pub update_database: bool,
    pub insert_database: bool,
    pub modify_database: bool,
    pub delete_database: bool,
    pub read_table: bool,
    pub assign: bool,
    pub find: bool,
    pub call_function: bool,
    pub call_method: bool,
}

impl Default for CheckSubrc {
    fn default() -> CheckSubrc {
        CheckSubrc {
            open_dataset: true,
            authority_check: true,
            select_single: true,
            select_table: true,
            allow_select_at_method_end: false,
            update_database: true,
            insert_database: true,
            modify_database: true,
            delete_database: true,
            read_table: true,
            assign: true,
            find: true,
            call_function: true,
            call_method: true,
        }
    }
}

/// One entry of abaplint's statement list: a statement or a comment.
enum Item {
    Comment(SyntaxToken),
    Statement(Statement),
}

impl Item {
    fn kind(&self) -> Option<K> {
        match self {
            Item::Comment(_) => None,
            Item::Statement(s) => Some(s.kind()),
        }
    }

    fn concat(&self) -> String {
        match self {
            Item::Comment(t) => t.text().to_ascii_uppercase(),
            Item::Statement(s) => format!("{}.", concat_tokens(s)).to_ascii_uppercase(),
        }
    }
}

/// The index of the statement closing the block of `items[index]`, as
/// abaplint's `findClosing`.
fn find_closing(items: &[Item], index: usize, open: &[K], close: K) -> Option<usize> {
    let mut depth = 0;
    for (i, item) in items.iter().enumerate().skip(index + 1) {
        let Some(kind) = item.kind() else { continue };
        if open.contains(&kind) {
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

fn is_select(stmt: &Statement) -> bool {
    stmt.kind() == K::SelectStmt && !stmt.syntax().parent().is_some_and(|p| p.kind() == K::SelectBlock)
}

/// Whether an `EXCEPTIONS` addition maps an exception to a value other than 0.
fn maps_exception_to_non_zero(stmt: &SyntaxNode) -> bool {
    for node in std::iter::once(stmt.clone()).chain(stmt.descendants().filter(|n| n.kind() == K::ParamGroup)) {
        let mut exceptions = false;
        for e in node.children_with_tokens() {
            match e {
                rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    let word = t.text().to_ascii_uppercase();
                    if matches!(
                        word.as_str(),
                        "EXPORTING" | "IMPORTING" | "TABLES" | "CHANGING" | "RECEIVING" | "EXCEPTIONS"
                    ) {
                        exceptions = word == "EXCEPTIONS";
                    }
                }
                rowan::NodeOrToken::Node(n) if exceptions && n.kind() == K::NamedArg => {
                    let value = n
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .skip_while(|t| t.kind() != K::Operator)
                        .nth(1)
                        .filter(|t| t.kind() == K::Number);
                    if value.is_none_or(|v| v.text().parse::<i64>() != Ok(0)) {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// `ASSIGN x TO <fs>.` with a static source: it always succeeds.
fn is_simple_assign(stmt: &Statement) -> bool {
    let node = stmt.syntax();
    let mut parts = node
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia() && e.kind() != K::Pragma && e.kind() != K::Period);
    let (Some(assign), Some(source), Some(to), Some(_target), None) =
        (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    assign.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("ASSIGN"))
        && to.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("TO"))
        && source.as_node().is_some_and(|n| {
            // `lo->('ATTR')` reads as `lo->` with an offset
            n.kind() != K::Dynamic
                && !n.descendants().any(|d| d.kind() == K::Dynamic)
                && !n
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .any(|t| t.kind() == K::Ident && (t.text().ends_with("->") || t.text().ends_with("=>")))
        })
}

/// The field symbol a statement assigns, upper case.
fn assigned_field_symbol(stmt: &Statement) -> Option<String> {
    let tokens = stmt.tokens();
    let at = tokens
        .iter()
        .position(|t| t.text().eq_ignore_ascii_case("TO") || t.text().eq_ignore_ascii_case("ASSIGNING"))?;
    tokens[at + 1..]
        .iter()
        .find(|t| t.text().starts_with('<'))
        .map(|t| t.text().to_ascii_uppercase())
}

/// A method call like `check_subrc( )`: the method reads `sy-subrc`.
fn calls_subrc_method(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::CallStmt => stmt.syntax().descendants_with_tokens().filter_map(|e| e.into_token()).any(|t| {
            t.kind() == K::Ident
                && t.text().to_ascii_uppercase().contains("SUBRC")
                && t.next_sibling_or_token().is_some_and(|n| n.kind() == K::ArgList)
        }),
        K::CallMethodStmt => stmt
            .syntax()
            .children()
            .find(|n| n.kind() == K::PathExpr)
            .and_then(|p| {
                p.children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| t.kind() == K::Ident)
                    .last()
            })
            .is_some_and(|t| t.text().to_ascii_uppercase().contains("SUBRC")),
        _ => false,
    }
}

impl CheckSubrc {
    /// Some(true) if the statement sets `sy-subrc` and nothing checks it and
    /// a pragma makes sense, Some(false) if it does not.
    fn unchecked(&self, items: &[Item], index: usize) -> Option<bool> {
        let Item::Statement(stmt) = &items[index] else { return None };
        let kind = stmt.kind();
        let concat = if kind == K::SelectStmt { items[index].concat() } else { String::new() };
        let mut fix = true;
        let mut dbcnt = false;
        let relevant = match kind {
            K::OpenDatasetStmt => {
                fix = false;
                self.open_dataset
            }
            K::AuthorityCheckStmt => {
                fix = false;
                self.authority_check
            }
            K::SelectStmt if !is_select(stmt) => return None,
            K::SelectStmt if concat.starts_with("SELECT SINGLE ") => {
                dbcnt = true;
                self.select_single && !concat.starts_with("SELECT SINGLE @ABAP_TRUE FROM ")
            }
            K::SelectStmt => {
                dbcnt = true;
                self.select_table && !concat.starts_with("SELECT COUNT( * ) ") && !concat.starts_with("SELECT COUNT(*) ")
            }
            K::UpdateDatabaseStmt => {
                dbcnt = true;
                self.update_database
            }
            K::DeleteDatabaseStmt => {
                dbcnt = true;
                self.delete_database
            }
            K::InsertDatabaseStmt => {
                dbcnt = true;
                let from_table = has_direct_keyword(stmt, "TABLE") && !has_direct_keyword(stmt, "ACCEPTING");
                self.insert_database && !from_table
            }
            K::ModifyDatabaseStmt => {
                dbcnt = true;
                self.modify_database
            }
            K::ModifyInternalStmt if is_plain_modify_from(stmt.syntax()) => {
                dbcnt = true;
                self.modify_database
            }
            K::ReadTableStmt => self.read_table,
            K::AssignStmt => self.assign && !is_simple_assign(stmt),
            K::FindStmt => self.find && !items[index].concat().contains(" MATCH COUNT "),
            K::CallFunctionStmt => {
                self.call_function
                    && !stmt.pragmas().iter().any(|t| t.text().eq_ignore_ascii_case("##FM_SUBRC_OK"))
                    && !has_direct_keyword(stmt, "UPDATE")
                    && !has_direct_keyword(stmt, "BACKGROUND")
                    && maps_exception_to_non_zero(stmt.syntax())
            }
            K::CallStmt | K::CallMethodStmt => self.call_method && maps_exception_to_non_zero(stmt.syntax()),
            _ => return None,
        };
        if !relevant || self.is_checked(items, index) || (dbcnt && checks_dbcnt(items, index)) {
            return None;
        }
        Some(fix)
    }

    fn is_checked(&self, items: &[Item], index: usize) -> bool {
        let Item::Statement(origin) = &items[index] else { return false };
        let check_tabix = origin.kind() == K::ReadTableStmt;
        let assigned = matches!(origin.kind(), K::AssignStmt | K::ReadTableStmt)
            .then(|| assigned_field_symbol(origin))
            .flatten();
        let mut i = index + 1;
        while i < items.len() {
            let item = &items[i];
            let concat = item.concat();
            match item.kind() {
                None => {
                    if concat.contains("EC CI_SUBRC") {
                        return true;
                    }
                }
                Some(K::EndIfStmt | K::EndCaseStmt | K::EndTryStmt | K::EndTestSeamStmt) => {}
                Some(K::ElseStmt | K::ElseIfStmt) => {
                    i = find_closing(items, i, &[K::IfStmt], K::EndIfStmt).unwrap_or(items.len());
                }
                Some(K::WhenStmt | K::WhenOthersStmt | K::WhenTypeStmt) => {
                    i = find_closing(items, i, &[K::CaseStmt, K::CaseTypeStmt], K::EndCaseStmt).unwrap_or(items.len());
                }
                Some(K::CatchStmt | K::CleanupStmt) => {
                    i = find_closing(items, i, &[K::TryStmt], K::EndTryStmt).unwrap_or(items.len());
                }
                Some(K::EndMethodStmt) => {
                    return self.allow_select_at_method_end && is_select(origin);
                }
                Some(_) => {
                    if let Some(fs) = &assigned
                        && (concat.contains(&format!("{fs} IS ASSIGNED"))
                            || concat.contains(&format!("{fs} IS NOT ASSIGNED")))
                    {
                        return true;
                    }
                    let Item::Statement(stmt) = item else { return false };
                    return concat.contains(" SY-SUBRC")
                        || (check_tabix && concat.contains(" SY-TABIX"))
                        || concat.contains("CL_ABAP_UNIT_ASSERT=>ASSERT_SUBRC")
                        || calls_subrc_method(stmt);
                }
            }
            i += 1;
        }
        false
    }
}

fn checks_dbcnt(items: &[Item], index: usize) -> bool {
    for item in &items[index + 1..] {
        match item.kind() {
            None | Some(K::EndIfStmt | K::EndTestSeamStmt) => {}
            Some(_) => return item.concat().contains("SY-DBCNT"),
        }
    }
    false
}

impl Rule for CheckSubrc {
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
        let items: Vec<Item> = statement_stream(file.syntax())
            .into_iter()
            .filter_map(|i| match i {
                StreamItem::Comment(t) => Some(Item::Comment(t)),
                StreamItem::Statement(n) => Statement::cast(n).map(Item::Statement),
            })
            .collect();
        let mut out = Vec::new();
        for index in 0..items.len() {
            let Some(fix) = self.unchecked(&items, index) else { continue };
            let Item::Statement(stmt) = &items[index] else { continue };
            let span = statement_span(stmt);
            let last = stmt
                .syntax()
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| matches!(t.kind(), K::Period | K::Comma))
                .last()
                .map(|t| u32::from(t.text_range().start()));
            // a part of a chained statement ends at the comma or period of the chain
            let next_comma = std::iter::successors(stmt.syntax().next_sibling_or_token(), |e| e.next_sibling_or_token())
                .find(|e| !e.kind().is_trivia())
                .filter(|e| matches!(e.kind(), K::Period | K::Comma))
                .map(|e| u32::from(e.text_range().start()));
            let insert_at = last.or(next_comma);
            out.push((span, fix.then_some(insert_at).flatten()));
        }
        for (span, insert_at) in out {
            match insert_at {
                Some(at) => cx.report_with_fix(
                    span,
                    "Check sy-subrc",
                    Fix {
                        title: "Add ##SUBRC_OK".into(),
                        edits: vec![TextEdit::insert(at, " ##SUBRC_OK")],
                        safe: false,
                    },
                ),
                None => cx.report(span, "Check sy-subrc"),
            }
        }
    }
}

declare_rule!(CheckSubrc);
