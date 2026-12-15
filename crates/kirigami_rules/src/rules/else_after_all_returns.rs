//! `else_after_all_returns`: `ELSE` after branches that all exit.

use crate::util::{delete_statement, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "else_after_all_returns",
    title: "ELSE after all branches exit",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `ELSE` of an `IF` whose `IF` and `ELSEIF` branches all end with \
                  `RETURN`, `EXIT`, `CONTINUE`, `RAISE` (not `RESUMABLE`) or `LEAVE`; the \
                  fix closes the `IF` before the former `ELSE` branch.",
    bad_example: "IF a = 1.\n  RETURN.\nELSE.\n  b = 2.\nENDIF.",
    good_example: "IF a = 1.\n  RETURN.\nENDIF.\nb = 2.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ElseAfterAllReturns {}

/// The last statement in a body, nested ones included.
fn last_statement(body: &SyntaxNode) -> Option<Statement> {
    body.descendants().filter_map(Statement::cast).last()
}

fn exits(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::ReturnStmt | K::ExitStmt | K::ContinueStmt => true,
        K::RaiseExceptionStmt | K::RaiseStmt => !crate::util::has_keyword(stmt, "RESUMABLE"),
        K::LeaveStmt => {
            let w = crate::util::concat_upper(stmt);
            !w.contains("LIST-PROCESSING") && !w.contains("AND RETURN")
        }
        _ => false,
    }
}

fn body_exits(holder: &SyntaxNode) -> bool {
    holder
        .children()
        .find(|n| n.kind() == K::Body)
        .and_then(|b| last_statement(&b))
        .is_some_and(|s| exits(&s))
}

impl Rule for ElseAfterAllReturns {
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
            // abaplint looks only at IF blocks that are not inside another
            if block.ancestors().skip(1).any(|a| a.kind() == K::IfBlock) {
                continue;
            }
            let Some(else_clause) = block.children().find(|n| n.kind() == K::ElseClause) else {
                continue;
            };
            if !body_exits(&block)
                || !block
                    .children()
                    .filter(|n| n.kind() == K::ElseIfClause)
                    .all(|c| body_exits(&c))
            {
                continue;
            }
            let Some(else_stmt) = else_clause.children().find_map(Statement::cast) else {
                continue;
            };
            let Some(endif) = block.children().filter_map(Statement::cast).find(|s| s.kind() == K::EndIfStmt)
            else {
                continue;
            };
            let span = statement_span(&else_stmt);
            let fix = Fix::safe(
                "Close the IF before the ELSE branch",
                close_before_else(text, span, statement_span(&endif)),
            );
            let message = "Redundant ELSE: all prior branches exit unconditionally";
            cx.report_with_fix(span, message, fix);
        }
    }
}

/// Replaces `ELSE.` with `ENDIF.` and drops the old `ENDIF`. When
/// `ENDIF` stands alone on its line, the former ELSE branch is also
/// moved out by one indentation level.
fn close_before_else(text: &str, else_span: Span, endif_span: Span) -> Vec<TextEdit> {
    let (else_start, else_end) = (else_span.start as usize, else_span.end as usize);
    let (endif_start, endif_end) = (endif_span.start as usize, endif_span.end as usize);
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    let indent = |at: usize| text[line_start(at)..at].len();
    let endif_line = line_start(endif_start);
    let endif_alone = text[endif_line..endif_start].trim().is_empty()
        && text[endif_end..].split('\n').next().is_some_and(|r| r.trim().is_empty());
    let body = &text[else_end..endif_line];
    let body_indent = body
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len());
    let delta = body_indent.map_or(0, |b| b.saturating_sub(indent(else_start)));
    let can_dedent = endif_alone
        && delta > 0
        && body
            .lines()
            .all(|l| l.trim().is_empty() || l.len() - l.trim_start_matches(' ').len() >= delta);
    if !can_dedent {
        return vec![
            TextEdit::replace(else_span, "ENDIF."),
            delete_statement(text, endif_span),
        ];
    }
    let mut out = String::from("ENDIF.");
    for (i, line) in body.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if line.len() >= delta && line[..delta].bytes().all(|b| b == b' ') {
            out.push_str(&line[delta..]);
        } else {
            out.push_str(line);
        }
    }
    // the line of the old ENDIF goes, with its line break
    let end = text[endif_end..].find('\n').map_or(text.len(), |i| endif_end + i + 1);
    let trimmed = out.trim_end_matches([' ', '\n']).to_string() + "\n";
    let out = if end == text.len() && !text.ends_with('\n') { trimmed.trim_end().to_string() } else { trimmed };
    vec![TextEdit::replace(Span::new(else_span.start, end as u32), out)]
}

declare_rule!(ElseAfterAllReturns);
