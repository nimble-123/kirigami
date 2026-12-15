//! `prefer_abap_bool_values`: `abap_true` and `abap_false` instead of `'X'`
//! and `' '` for variables of type `abap_bool`.

use crate::util::{concat_node, has_syntax_errors, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "prefer_abap_bool_values",
    title: "Prefer abap_true and abap_false",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `'X'` and `' '` assigned to or compared with a variable the file \
                  declares as `abap_bool`, also as results of `COND` and `SWITCH`; the fix \
                  writes `abap_true` or `abap_false`.",
    bad_example: "DATA is_valid TYPE abap_bool.\nis_valid = 'X'.",
    good_example: "DATA is_valid TYPE abap_bool.\nis_valid = abap_true.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferAbapBoolValues {}

const VALID: &[&str] = &["ABAP_TRUE", "ABAP_FALSE", "ABAP_UNDEFINED"];

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

fn text_of(e: &SyntaxElement) -> String {
    match e {
        rowan::NodeOrToken::Node(n) => concat_node(n),
        rowan::NodeOrToken::Token(t) => t.text().to_string(),
    }
}

/// The first character literal of an operand.
fn first_literal(e: &SyntaxElement) -> Option<SyntaxToken> {
    match e {
        rowan::NodeOrToken::Token(t) => (t.kind() == K::CharLiteral).then(|| t.clone()),
        rowan::NodeOrToken::Node(n) => n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == K::CharLiteral),
    }
}

fn check_literal(cx: &mut Context<'_>, e: &SyntaxElement) {
    let Some(t) = first_literal(e) else { return };
    let (value, message) = match t.text() {
        "'X'" => ("abap_true", "Use abap_true instead of 'X'"),
        "' '" => ("abap_false", "Use abap_false instead of ' '"),
        _ => return,
    };
    let span = token_span(&t);
    cx.report_with_fix(span, message, Fix::safe(format!("Use {value}"), vec![TextEdit::replace(span, value)]));
}

/// The results of `COND` (after `THEN` and `ELSE`) and of `SWITCH`.
fn branch_results(ctor: &SyntaxNode) -> Vec<SyntaxElement> {
    let mut out = Vec::new();
    let mut after = false;
    for e in significant(ctor) {
        if let Some(t) = e.as_token()
            && t.kind() == K::Keyword
        {
            let w = t.text().to_ascii_uppercase();
            after = w == "THEN" || w == "ELSE";
            continue;
        }
        if after {
            out.push(e);
            after = false;
        }
    }
    out
}

impl Rule for PreferAbapBoolValues {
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
        let mut bools: HashSet<String> = HashSet::new();
        for stmt in file.statements() {
            if !matches!(stmt.kind(), K::DataStmt | K::ClassDataStmt | K::FieldSymbolStmt) {
                continue;
            }
            let Some(name) = stmt.syntax().descendants().find(|n| n.kind() == K::TypeName) else {
                continue;
            };
            if !concat_node(&name).eq_ignore_ascii_case("abap_bool") {
                continue;
            }
            let ident = match stmt.syntax().children().find_map(Declaration::cast) {
                Some(d) => d
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident),
                None => stmt
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident),
            };
            if let Some(ident) = ident {
                bools.insert(ident.text().to_ascii_uppercase());
            }
        }
        if bools.is_empty() {
            return;
        }
        for stmt in file.statements() {
            match stmt.kind() {
                K::AssignmentStmt => {
                    let parts = significant(stmt.syntax());
                    let (Some(target), Some(op), Some(source)) = (parts.first(), parts.get(1), parts.get(2)) else {
                        continue;
                    };
                    if op.as_token().is_none_or(|t| t.text() != "=")
                        || !bools.contains(&text_of(target).to_ascii_uppercase())
                    {
                        continue;
                    }
                    let ctor = source
                        .as_node()
                        .filter(|n| n.kind() == K::ConstructorExpr)
                        .and_then(|n| {
                            let first = n.first_token()?;
                            let w = first.text().to_ascii_uppercase();
                            (w == "COND" || w == "SWITCH").then(|| n.clone())
                        });
                    match ctor {
                        Some(c) => {
                            for r in branch_results(&c) {
                                check_literal(cx, &r);
                            }
                        }
                        None => check_literal(cx, source),
                    }
                }
                K::IfStmt | K::ElseIfStmt => {
                    let Some(cond) = stmt.syntax().children().next() else { continue };
                    let mut stack = vec![cond];
                    while let Some(n) = stack.pop() {
                        match n.kind() {
                            K::LogicalExpr | K::NotExpr | K::ParenExpr => {
                                stack.extend(n.children());
                            }
                            K::ComparisonExpr => {
                                let ops: Vec<SyntaxElement> = significant(&n)
                                    .into_iter()
                                    .filter(|e| {
                                        e.as_token().is_none_or(|t| {
                                            !matches!(t.kind(), K::Operator | K::Keyword)
                                        })
                                    })
                                    .collect();
                                if ops.len() < 2 {
                                    continue;
                                }
                                let left = text_of(&ops[0]).to_ascii_uppercase();
                                let right = text_of(&ops[1]).to_ascii_uppercase();
                                if bools.contains(&left) && !VALID.contains(&right.as_str()) {
                                    check_literal(cx, &ops[1]);
                                } else if bools.contains(&right) && !VALID.contains(&left.as_str()) {
                                    check_literal(cx, &ops[0]);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

declare_rule!(PreferAbapBoolValues);
