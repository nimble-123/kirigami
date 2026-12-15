//! `subrc_after_assign`: `sy-subrc` checked right after `ASSIGN`.

use crate::util::{concat_tokens, ends_loop, starts_loop, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "subrc_after_assign",
    title: "sy-subrc checked after ASSIGN",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports a `sy-subrc` check right after an `ASSIGN`; `IS [NOT] ASSIGNED` asks \
                  the field symbol directly. A failed `ASSIGN` keeps the previous binding, so \
                  in a loop or after an earlier binding `UNASSIGN` must come first. The fix is \
                  offered only when the field symbol is declared in the procedure, bound only \
                  by this `ASSIGN`, and not in a loop. `ASSIGN COMPONENT` is left alone.",
    bad_example: "ASSIGN (lv_name) TO <attri>.\nIF sy-subrc = 0.\n  WRITE <attri>.\nENDIF.",
    good_example: "ASSIGN (lv_name) TO <attri>.\nIF <attri> IS ASSIGNED.\n  WRITE <attri>.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SubrcAfterAssign {}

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

/// The field symbol of a target node: `<fs>` or `FIELD-SYMBOL(<fs>)`.
fn field_symbol(node: &SyntaxNode) -> Option<SyntaxToken> {
    if !matches!(node.kind(), K::PathExpr | K::InlineDecl) {
        return None;
    }
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident && t.text().starts_with('<'))
}

/// The field-symbol targets of a statement: after `TO` of `ASSIGN`, after
/// any `ASSIGNING`.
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

impl Rule for SubrcAfterAssign {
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
        let mut out: Vec<(Span, String, Option<TextEdit>)> = Vec::new();
        for (i, stmt) in statements.iter().enumerate() {
            if stmt.kind() != K::AssignStmt {
                continue;
            }
            let first_operand = stmt
                .syntax()
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .nth(1);
            if first_operand.is_some_and(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("COMPONENT")))
            {
                continue;
            }
            let Some(target) = targets(stmt).into_iter().next() else { continue };
            let Some(fs_token) = field_symbol(&target) else { continue };
            let fs = fs_token.text().to_string();
            let upper = fs.to_uppercase();
            let Some(check) = next_check(&statements[i + 1..], &upper) else { continue };
            let mut message = format!("sy-subrc checked after ASSIGN, use {fs} IS [NOT] ASSIGNED");
            let before = &statements[..i];
            let mut fix = None;
            if innermost_loop(before) {
                message.push_str(&format!(" with UNASSIGN {fs} before the ASSIGN, it is inside a loop"));
            } else if bound_earlier(before, &upper) {
                message.push_str(&format!(" with UNASSIGN {fs} before the ASSIGN, {fs} is bound earlier"));
            } else if target.kind() != K::InlineDecl && !declared(before, &upper) {
                message.push_str(&format!(
                    " with UNASSIGN {fs} before the ASSIGN, {fs} is not declared in this method"
                ));
            } else {
                fix = build_fix(check, &fs);
            }
            out.push((statement_span(check), message, fix));
        }
        for (span, message, fix) in out {
            match fix {
                Some(edit) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Check IS ASSIGNED".into(),
                        edits: vec![edit],
                        safe: false,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

fn next_check<'s>(after: &'s [Statement], fs: &str) -> Option<&'s Statement> {
    for stmt in after {
        if matches!(stmt.kind(), K::EndIfStmt | K::EndTestSeamStmt) {
            continue;
        }
        let concat = concat_tokens(stmt).to_uppercase();
        if concat.contains(&format!("{fs} IS ASSIGNED")) || concat.contains(&format!("{fs} IS NOT ASSIGNED")) {
            return None;
        }
        return concat.contains("SY-SUBRC").then_some(stmt);
    }
    None
}

fn innermost_loop(before: &[Statement]) -> bool {
    let mut depth = 0;
    for stmt in before.iter().rev() {
        if is_boundary(stmt) {
            break;
        }
        if ends_loop(stmt) {
            depth += 1;
        } else if starts_loop(stmt) {
            if depth == 0 {
                return true;
            }
            depth -= 1;
        }
    }
    false
}

fn bound_earlier(before: &[Statement], fs: &str) -> bool {
    before
        .iter()
        .rev()
        .take_while(|s| !is_boundary(s))
        .any(|s| {
            targets(s)
                .iter()
                .any(|t| field_symbol(t).is_some_and(|f| f.text().eq_ignore_ascii_case(fs)))
        })
}

fn declared(before: &[Statement], fs: &str) -> bool {
    before
        .iter()
        .rev()
        .take_while(|s| !is_boundary(s))
        .filter(|s| s.kind() == K::FieldSymbolStmt)
        .any(|s| {
            s.syntax()
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Ident)
                .is_some_and(|t| t.text().eq_ignore_ascii_case(fs))
        })
}

/// Replaces `sy-subrc = 0` or `sy-subrc <> 0`, also inside a longer
/// condition.
fn build_fix(stmt: &Statement, fs: &str) -> Option<TextEdit> {
    let tokens = stmt.tokens();
    for i in 0..tokens.len().saturating_sub(4) {
        if !tokens[i].text().eq_ignore_ascii_case("SY")
            || tokens[i + 1].text() != "-"
            || !tokens[i + 2].text().eq_ignore_ascii_case("SUBRC")
        {
            continue;
        }
        if tokens[i + 4].text() != "0" {
            return None;
        }
        let op = tokens[i + 3].text().to_uppercase();
        let replacement = match op.as_str() {
            "=" | "EQ" => format!("{fs} IS ASSIGNED"),
            "<>" | "NE" => format!("{fs} IS NOT ASSIGNED"),
            _ => return None,
        };
        let span = Span::new(token_span(&tokens[i]).start, token_span(&tokens[i + 4]).end);
        return Some(TextEdit::replace(span, replacement));
    }
    None
}

declare_rule!(SubrcAfterAssign);
