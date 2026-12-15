//! `identical_contents`: the same first or last statement in every branch
//! of an `IF`.

use crate::util::{has_syntax_errors, join_tokens, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "identical_contents",
    title: "Identical contents",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports an `IF` with `ELSE` whose branches all start or all end with the same \
                  statement: move it out of the `IF`. Statements are compared as written, case \
                  included; chained statements are ignored.",
    bad_example: "IF foo = bar.\n  WRITE 'bar'.\n  WRITE 'world'.\nELSE.\n  WRITE 'foo'.\n  WRITE 'world'.\nENDIF.",
    good_example: "IF foo = bar.\n  WRITE 'bar'.\nELSE.\n  WRITE 'foo'.\nENDIF.\nWRITE 'world'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IdenticalContents {}

/// An item of a body: a statement (a chain part counts on its own) or a
/// block.
#[derive(Clone)]
struct Item {
    node: SyntaxNode,
    chained: bool,
}

fn items(body: &SyntaxNode) -> Vec<Item> {
    let mut out = Vec::new();
    for child in body.children() {
        match child.kind() {
            K::EmptyStmt => {}
            K::ChainStmt => {
                out.extend(
                    child
                        .children()
                        .filter(|n| n.kind().is_statement() && n.kind() != K::EmptyStmt)
                        .map(|node| Item { node, chained: true }),
                );
            }
            _ => out.push(Item {
                chained: child.descendants().find(|n| n.kind().is_statement()).is_some_and(|s| {
                    s.parent().is_some_and(|p| p.kind() == K::ChainStmt)
                }),
                node: child,
            }),
        }
    }
    out
}

/// The period or comma that ends a statement.
fn terminator(stmt: &SyntaxNode) -> Option<SyntaxToken> {
    let own = stmt
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Period);
    own.or_else(|| {
        stmt.siblings_with_tokens(rowan::Direction::Next)
            .skip(1)
            .filter_map(|e| e.into_token())
            .find(|t| matches!(t.kind(), K::Comma | K::Period))
    })
}

/// abaplint's `concatTokens` of a statement or structure: the statements
/// with their periods, run together.
fn concat(node: &SyntaxNode) -> String {
    let stmts: Vec<SyntaxNode> = if node.kind().is_statement() {
        vec![node.clone()]
    } else {
        node.descendants().filter(|n| n.kind().is_statement() && n.kind() != K::EmptyStmt).collect()
    };
    let mut out = String::new();
    for stmt in stmts {
        let Some(s) = Statement::cast(stmt.clone()) else { continue };
        let mut tokens = s.tokens();
        tokens.extend(terminator(&stmt));
        out.push_str(&join_tokens(&tokens));
    }
    out
}

fn body_of(clause: &SyntaxNode) -> Option<SyntaxNode> {
    clause.children().find(|n| n.kind() == K::Body)
}

fn same(a: Option<&Item>, b: Option<&Item>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if concat(&a.node) == concat(&b.node))
}

fn identical(block: &SyntaxNode) -> bool {
    let if_items = body_of(block).map(|b| items(&b)).unwrap_or_default();
    let Some(else_body) = block.children().find(|n| n.kind() == K::ElseClause).and_then(|c| body_of(&c))
    else {
        return false;
    };
    let else_items = items(&else_body);
    let elseifs: Vec<Vec<Item>> = block
        .children()
        .filter(|n| n.kind() == K::ElseIfClause)
        .map(|c| body_of(&c).map(|b| items(&b)).unwrap_or_default())
        .collect();
    let (if_first, if_last) = (if_items.first(), if_items.last());
    let (else_first, else_last) = (else_items.first(), else_items.last());
    if !elseifs.is_empty() {
        if if_first.is_none() || else_first.is_none() {
            return false;
        }
        let first = elseifs.iter().all(|e| same(if_first, e.first()) && same(else_first, e.first()));
        let last = elseifs.iter().all(|e| same(if_last, e.last()) && same(else_last, e.last()));
        return first || last;
    }
    if if_first.is_none_or(|i| i.chained) || else_first.is_none() {
        return false;
    }
    if same(if_first, else_first) {
        return true;
    }
    if if_last.is_none_or(|i| i.chained) {
        return false;
    }
    same(if_last, else_last)
}

impl Rule for IdenticalContents {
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
        let spans: Vec<_> = file
            .syntax()
            .descendants()
            .filter(|n| n.kind() == K::IfBlock && identical(n))
            .filter_map(|n| {
                n.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia() && !t.kind().is_comment())
            })
            .map(|t| token_span(&t))
            .collect();
        for span in spans {
            cx.report(span, "Identical contents");
        }
    }
}

declare_rule!(IdenticalContents);
