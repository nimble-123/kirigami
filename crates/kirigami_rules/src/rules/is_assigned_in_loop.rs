//! `is_assigned_in_loop`: `IS [NOT] ASSIGNED` after a failable binding in a
//! loop.

use crate::util::{concat_tokens, ends_loop, starts_loop, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "is_assigned_in_loop",
    title: "IS ASSIGNED after READ TABLE or ASSIGN in a loop",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `IS [NOT] ASSIGNED` after a `READ TABLE ... ASSIGNING` or an `ASSIGN` \
                  inside a loop without `UNASSIGN` before it: a failed statement keeps the \
                  binding of an earlier iteration. Not reported: a check that also reads \
                  `sy-subrc`, an `ASSIGN` that cannot fail (a static source without \
                  dereference, table expression or dynamic part), and loops outside of the \
                  procedure. The fix inserts the `UNASSIGN`, not for inline field symbols or \
                  chained statements.",
    bad_example: "LOOP AT lt_cells INTO ls_cell.\n  READ TABLE lt_styles ASSIGNING <style> WITH KEY id = ls_cell-style.\n  IF <style> IS ASSIGNED.\n    ls_cell-format = <style>-format.\n  ENDIF.\nENDLOOP.",
    good_example: "LOOP AT lt_cells INTO ls_cell.\n  UNASSIGN <style>.\n  READ TABLE lt_styles ASSIGNING <style> WITH KEY id = ls_cell-style.\n  IF <style> IS ASSIGNED.\n    ls_cell-format = <style>-format.\n  ENDIF.\nENDLOOP.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IsAssignedInLoop {}

fn is_boundary(stmt: &Statement) -> bool {
    matches!(
        stmt.kind(),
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

fn field_symbol(node: &SyntaxNode) -> Option<SyntaxToken> {
    if !matches!(node.kind(), K::PathExpr | K::InlineDecl) {
        return None;
    }
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident && t.text().starts_with('<'))
}

/// The field-symbol targets: after `TO` of `ASSIGN`, after any `ASSIGNING`.
fn targets(stmt: &Statement) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut after = false;
    for e in stmt.syntax().descendants_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if !t.kind().is_trivia() => {
                let word = t.text();
                let to = word.eq_ignore_ascii_case("TO")
                    && stmt.kind() == K::AssignStmt
                    && t.parent().is_some_and(|p| &p == stmt.syntax());
                after = t.kind() == K::Keyword && (to || word.eq_ignore_ascii_case("ASSIGNING"));
            }
            rowan::NodeOrToken::Node(n) => {
                if after {
                    out.push(n);
                }
                after = false;
            }
            _ => {}
        }
    }
    out
}

fn bound_field_symbol(stmt: &Statement) -> Option<SyntaxToken> {
    targets(stmt).first().and_then(field_symbol)
}

/// The field symbol bound by `READ TABLE ... ASSIGNING` or an `ASSIGN`
/// that can fail.
fn bound_by_failable(stmt: &Statement) -> Option<SyntaxToken> {
    match stmt.kind() {
        K::ReadTableStmt => bound_field_symbol(stmt),
        K::AssignStmt => {
            let source: Vec<SyntaxElement> = stmt
                .syntax()
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .skip(1)
                .take_while(|e| !e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("TO")))
                .collect();
            let first = source.first()?;
            let keyword = |w: &str| {
                first
                    .as_token()
                    .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(w))
            };
            let failable = keyword("COMPONENT")
                || keyword("TABLE")
                || source.iter().any(|e| {
                    e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("INCREMENT"))
                        || e.as_node().is_some_and(dynamic_or_dereference)
                });
            if !failable {
                return None;
            }
            bound_field_symbol(stmt)
        }
        _ => None,
    }
}

fn dynamic_or_dereference(node: &SyntaxNode) -> bool {
    if matches!(node.kind(), K::Dynamic | K::TableExpr) || node.descendants().any(|d| matches!(d.kind(), K::Dynamic | K::TableExpr)) {
        return true;
    }
    let tokens: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    tokens.windows(2).any(|w| {
        (w[0].text() == "->" && w[1].text() == "*")
            // `lo->(name)`: a dynamic component
            || ((w[0].text().ends_with("->") || w[0].text().ends_with("=>")) && w[1].text() == "(")
    })
}

fn mentions(stmt: &Statement, fs: &str) -> bool {
    stmt.syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| t.kind() == K::Ident && t.text().eq_ignore_ascii_case(fs))
}

fn binds(stmt: &Statement, fs: &str) -> bool {
    targets(stmt)
        .iter()
        .any(|t| field_symbol(t).is_some_and(|f| f.text().eq_ignore_ascii_case(fs)))
}

fn innermost_loop(statements: &[Statement], index: usize) -> Option<usize> {
    let mut depth = 0;
    for i in (0..index).rev() {
        let stmt = &statements[i];
        if is_boundary(stmt) {
            break;
        }
        if ends_loop(stmt) {
            depth += 1;
        } else if starts_loop(stmt) {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

fn next_check<'s>(statements: &'s [Statement], index: usize, fs: &str) -> Option<&'s Statement> {
    let mut depth = 0;
    for stmt in &statements[index + 1..] {
        if is_boundary(stmt) {
            return None;
        }
        if starts_loop(stmt) {
            depth += 1;
        } else if ends_loop(stmt) {
            if depth == 0 {
                return None;
            }
            depth -= 1;
        }
        let concat = concat_tokens(stmt).to_uppercase();
        if concat.contains(&format!("{fs} IS ASSIGNED")) || concat.contains(&format!("{fs} IS NOT ASSIGNED")) {
            return (!concat.contains("SY-SUBRC")).then_some(stmt);
        }
        if (stmt.kind() == K::UnassignStmt && mentions(stmt, fs)) || binds(stmt, fs) {
            return None;
        }
    }
    None
}

impl Rule for IsAssignedInLoop {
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
        let statements: Vec<Statement> = file.statements().collect();
        let text = cx.text();
        let mut out = Vec::new();
        for (i, stmt) in statements.iter().enumerate() {
            let Some(token) = bound_by_failable(stmt) else { continue };
            let name = token.text().to_string();
            let fs = name.to_uppercase();
            let Some(start) = innermost_loop(&statements, i) else { continue };
            if statements[start + 1..i]
                .iter()
                .any(|s| s.kind() == K::UnassignStmt && mentions(s, &fs))
            {
                continue;
            }
            let Some(check) = next_check(&statements, i, &fs) else { continue };
            let read = stmt.kind() == K::ReadTableStmt;
            let message = format!(
                "{} in a loop keeps the previous binding of {name} when it fails, UNASSIGN {name} before it{}",
                if read { "READ TABLE" } else { "ASSIGN" },
                if read { " or check sy-subrc" } else { "" }
            );
            let inline = stmt.syntax().descendants().any(|d| {
                d.kind() == K::InlineDecl
                    && d.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("FIELD-SYMBOL"))
            });
            let fix = (stmt.chain().is_none() && !inline).then(|| {
                let at = statement_span(stmt).start;
                let line_start = text[..at as usize].rfind('\n').map_or(0, |p| p + 1);
                let indent = " ".repeat(text[line_start..at as usize].chars().count());
                TextEdit::insert(at, format!("UNASSIGN {name}.\n{indent}"))
            });
            out.push((statement_span(check), message, fix));
        }
        for (span, message, fix) in out {
            match fix {
                Some(edit) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Insert UNASSIGN".into(),
                        edits: vec![edit],
                        safe: false,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(IsAssignedInLoop);
