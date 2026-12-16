//! `sql_escape_host_variables`: host variables in Open SQL without `@`.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use rowan::NodeOrToken;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sql_escape_host_variables",
    title: "Escape SQL host variables",
    group: Group::Syntax,
    tags: &[Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Error,
    description: "Escape host variables in Open SQL with `@`. Reports the first unescaped \
                  operand and the first unescaped target of each statement.",
    bad_example: "SELECT * FROM tab INTO TABLE res WHERE field = val.",
    good_example: "SELECT * FROM tab INTO TABLE @res WHERE field = @val.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str = "Escape SQL host variables";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SqlEscapeHostVariables {}

impl Rule for SqlEscapeHostVariables {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }

    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        let kind = stmt.kind();
        let modify_db = kind == K::ModifyInternalStmt && plain_modify(stmt.syntax());
        if !modify_db && !matches!(
            kind,
            K::UpdateDatabaseStmt
                | K::ModifyDatabaseStmt
                | K::SelectStmt
                | K::InsertDatabaseStmt
                | K::DeleteDatabaseStmt
        ) || cx
            .file
            .name
            .is_some_and(|n| n.object_type == "INTF" || n.object_type == "TYPE")
        {
            return;
        }
        let node = stmt.syntax();
        let sources: Vec<SyntaxToken> = node
            .descendants()
            .filter(is_operand)
            .filter(|p| {
                is_source(p)
                    && first_token(p).is_some_and(|t| t.text() != "@")
                    && !p.ancestors().take_while(|a| a != node).any(|a| a.kind() == K::SqlHost)
                    && !((modify_db || kind == K::ModifyDatabaseStmt)
                        && first_token(p)
                            .is_some_and(|t| t.text().to_ascii_uppercase().starts_with("LS_")))
            })
            .filter_map(|p| first_token(&p))
            .collect();
        report(&sources, cx);
        let targets: Vec<SyntaxToken> = node
            .descendants()
            .filter(|n| n.kind() == K::SqlInto)
            .flat_map(|into| unescaped_targets(&into))
            .collect();
        report(&targets, cx);
    }
}

/// `MODIFY dbtab FROM wa`, which abaplint parses as a database statement.
fn plain_modify(node: &SyntaxNode) -> bool {
    let parts: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|e| e.as_token().is_none_or(|t| !t.kind().is_trivia() && t.kind() != K::Period))
        .collect();
    parts.len() == 4
        && parts[1].kind() == K::PathExpr
        && !parts[1].to_string().eq_ignore_ascii_case("SCREEN")
        && is_word(&Some(parts[2].clone()), "FROM")
        && parts[3].kind() == K::PathExpr
}

/// A variable operand; `field(15)` is an offset, not an SQL function.
fn is_operand(n: &SyntaxNode) -> bool {
    match n.kind() {
        K::PathExpr => true,
        K::SqlFunc => n.children().find(|c| c.kind() == K::ArgList).is_some_and(|args| {
            let inner: Vec<_> = args
                .children_with_tokens()
                .filter(|e| e.as_token().is_none_or(|t| !t.kind().is_trivia()))
                .collect();
            inner.len() == 3
                && (matches!(inner[1].kind(), K::Number | K::PathExpr)
                    || inner[1].as_node().is_some_and(|n| {
                        n.kind() == K::Literal && n.first_token().is_some_and(|t| t.kind() == K::Number)
                    }))
                && !args.text().to_string().contains(char::is_whitespace)
        }),
        _ => false,
    }
}

/// Reports the first token; the fix escapes all of them, so that one
/// `kirigami fix` run escapes the whole statement.
fn report(tokens: &[SyntaxToken], cx: &mut Context<'_>) {
    let Some(first) = tokens.first() else { return };
    let edits = tokens
        .iter()
        .map(|t| TextEdit::insert(token_span(t).start, "@"))
        .collect();
    cx.report_with_fix(token_span(first), MESSAGE, Fix::safe("Escape with @", edits));
}

fn first_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .find(|t| !t.kind().is_trivia())
}

/// The element before `e` among its siblings, trivia skipped.
fn previous(e: &SyntaxElement) -> Option<SyntaxElement> {
    let mut p = e.prev_sibling_or_token();
    while let Some(x) = &p {
        if x.as_token().is_some_and(|t| t.kind().is_trivia()) {
            p = x.prev_sibling_or_token();
        } else {
            break;
        }
    }
    p
}

fn is_word(e: &Option<SyntaxElement>, word: &str) -> bool {
    e.as_ref()
        .and_then(|e| e.as_token().cloned())
        .is_some_and(|t| t.text().eq_ignore_ascii_case(word))
}

/// A variable that abaplint parses as an SQL source without `@`: an operand
/// right of a comparison (not `alias~column`), after `FOR ALL ENTRIES IN`, the
/// value of `SET column =`, or the work area or table after `FROM` or
/// `VALUES`.
fn is_source(path: &SyntaxNode) -> bool {
    let Some(parent) = path.parent() else { return false };
    let prev = previous(&NodeOrToken::Node(path.clone()));
    match parent.kind() {
        K::ComparisonExpr => {
            prev.is_some()
                && !path
                    .children_with_tokens()
                    .any(|e| e.as_token().is_some_and(|t| t.text() == "~"))
        }
        K::SqlField => {
            is_word(&prev, "=")
                && parent
                    .parent()
                    .is_some_and(|g| g.kind() == K::UpdateDatabaseStmt)
        }
        K::SqlSelect => {
            is_word(&prev, "IN")
                && previous(prev.as_ref().unwrap_or(&NodeOrToken::Node(path.clone())))
                    .is_some_and(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("ENTRIES")))
        }
        K::InsertDatabaseStmt
        | K::ModifyDatabaseStmt
        | K::ModifyInternalStmt
        | K::UpdateDatabaseStmt
        | K::DeleteDatabaseStmt => {
            is_word(&prev, "FROM") || is_word(&prev, "TABLE") || is_word(&prev, "VALUES")
        }
        _ => false,
    }
}

/// The first tokens of the targets of `INTO` without `@`.
fn unescaped_targets(into: &SyntaxNode) -> Vec<SyntaxToken> {
    let mut out = Vec::new();
    let mut escaped = false;
    for e in into.children_with_tokens() {
        match e {
            NodeOrToken::Token(t) if t.kind() == K::At => escaped = true,
            NodeOrToken::Node(n) if matches!(n.kind(), K::PathExpr | K::InlineDecl) => {
                if !escaped {
                    out.extend(first_token(&n));
                }
                escaped = false;
            }
            _ => {}
        }
    }
    out
}

declare_rule!(SqlEscapeHostVariables);
