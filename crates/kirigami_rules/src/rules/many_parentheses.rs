//! `many_parentheses`: parentheses that can be removed without changing
//! the meaning.

use crate::util::{node_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxNode};
use kirigami_parser::NodeOrToken;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "many_parentheses",
    title: "Too many parentheses",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports parentheses that can be removed: around a single comparison, \
                  around a condition whose parts all use the same operator as the condition \
                  around it, around the left operand of a comparison, around a single \
                  operand at the end of an assignment's source and around a single target \
                  of `SELECT … INTO ( … )`.",
    bad_example: "IF ( destination IS INITIAL ).\nENDIF.\nIF foo = boo AND ( bar = lar AND moo = loo ).\nENDIF.",
    good_example: "IF destination IS INITIAL.\nENDIF.\nIF foo = boo AND bar = lar AND moo = loo.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ManyParentheses {}

const SQL_STATEMENTS: &[K] = &[
    K::SelectStmt,
    K::WithStmt,
    K::InsertDatabaseStmt,
    K::UpdateDatabaseStmt,
    K::ModifyDatabaseStmt,
    K::DeleteDatabaseStmt,
    K::OpenCursorStmt,
    K::FetchStmt,
];

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

/// The node between the parentheses of a `ParenExpr`.
fn inner(paren: &SyntaxNode) -> Option<SyntaxNode> {
    paren.children().next()
}

/// Whether a node is (part of) a logical condition.
fn is_cond(node: &SyntaxNode) -> bool {
    match node.kind() {
        K::LogicalExpr | K::NotExpr | K::ComparisonExpr => true,
        K::ParenExpr => {
            inner(node).is_some_and(|i| is_cond(&i))
                || node.parent().is_some_and(|p| matches!(p.kind(), K::LogicalExpr | K::NotExpr))
        }
        _ => false,
    }
}

fn is_cond_paren(node: &SyntaxNode) -> bool {
    node.kind() == K::ParenExpr && is_cond(node) && !is_for_where(node)
}

/// The parentheses of `FOR … WHERE ( … )`, which belong to the syntax.
fn is_for_where(node: &SyntaxNode) -> bool {
    node.kind() == K::ParenExpr
        && node.parent().is_some_and(|p| p.kind() == K::ConstructorExpr)
        && is_component_cond(node)
}

fn cond_like(node: &SyntaxNode) -> bool {
    is_cond(node) && !is_for_where(node)
}

/// Whether the condition belongs to SQL, which abaplint parses as other
/// expressions.
fn in_sql(node: &SyntaxNode) -> bool {
    node.ancestors().any(|n| {
        matches!(n.kind(), K::SqlSelect | K::SqlSource | K::SqlJoin | K::SqlCase | K::SqlField | K::SqlFunc)
            || SQL_STATEMENTS.contains(&n.kind())
    })
}

/// Whether the condition follows `WHERE` of an internal table statement
/// (abaplint's `ComponentCond`).
fn is_component_cond(root: &SyntaxNode) -> bool {
    root.siblings_with_tokens(rowan::Direction::Prev)
        .skip(1)
        .find(|e| !e.kind().is_trivia())
        .and_then(|e| e.into_token())
        .is_some_and(|t| t.text().eq_ignore_ascii_case("WHERE"))
}

/// The parts and operators of a condition, with `AND`/`OR` chains flattened
/// as abaplint's `Cond` lists them.
fn flatten(node: &SyntaxNode, items: &mut Vec<SyntaxNode>, ops: &mut Vec<String>) {
    if node.kind() != K::LogicalExpr {
        items.push(node.clone());
        return;
    }
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Node(n) if n.kind() == K::LogicalExpr => flatten(&n, items, ops),
            NodeOrToken::Node(n) => items.push(n),
            NodeOrToken::Token(t) if t.kind() == K::Keyword => ops.push(t.text().to_ascii_uppercase()),
            NodeOrToken::Token(_) => {}
        }
    }
}

/// The operator of a condition: empty for a single part, `MIXED` for more
/// than one kind.
fn comparator(cond: &SyntaxNode) -> String {
    let (mut items, mut ops) = (Vec::new(), Vec::new());
    flatten(cond, &mut items, &mut ops);
    let mut result = String::new();
    for op in ops {
        if result.is_empty() {
            result = op;
        } else if result != op {
            return "MIXED".into();
        }
    }
    result
}

/// A `NOT` in front of parentheses, possibly repeated.
fn negated_paren(node: &SyntaxNode) -> bool {
    let mut n = node.clone();
    while n.kind() == K::NotExpr {
        match n.children().next() {
            Some(c) => n = c,
            None => return false,
        }
    }
    node.kind() == K::NotExpr && is_cond_paren(&n)
}

impl ManyParentheses {
    fn analyze_condition(&self, root: &SyntaxNode, component: bool, out: &mut Vec<Finding>) {
        let (mut items, mut ops) = (Vec::new(), Vec::new());
        flatten(root, &mut items, &mut ops);
        let mut found_issues = Vec::new();
        let mut currents: Vec<String> = ops;
        let mut found = false;
        for item in &items {
            if negated_paren(item) {
                return;
            }
            if is_cond_paren(item) {
                let Some(i) = inner(item) else { return };
                let current = comparator(&i);
                if !current.is_empty() {
                    found = true;
                    currents.push(current);
                }
            } else if item.kind() == K::ComparisonExpr && !component {
                let parts = significant(item);
                if parts.len() == 3
                    && let Some(NodeOrToken::Node(lhs)) = parts.first()
                {
                    let text = lhs.text().to_string();
                    let text = text.trim();
                    if text.starts_with('(') && text.ends_with(')') {
                        found_issues.push(Finding {
                            span: first_token_span(item),
                            message: "Parentheses can be removed",
                            fix: None,
                        });
                    }
                }
            }
        }
        currents.dedup();
        let mut distinct = currents.clone();
        distinct.sort();
        distinct.dedup();
        if distinct.len() > 1 {
            return;
        }
        out.extend(found_issues);
        if let Some(c) = distinct.first()
            && c != "MIXED"
            && found
        {
            out.push(Finding {
                span: first_token_span(root),
                message: "Too many parentheses, complex",
                fix: None,
            });
        }
    }
}

fn first_token_span(node: &SyntaxNode) -> abap_syntax::Span {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
        .map_or_else(|| node_span(node), |t| token_span(&t))
}

struct Finding {
    span: abap_syntax::Span,
    message: &'static str,
    fix: Option<(abap_syntax::Span, String)>,
}

/// Removing the parentheses around `paren`: the fix replaces them with the
/// text between them.
fn unwrap(paren: &SyntaxNode, inner: &SyntaxNode) -> (abap_syntax::Span, String) {
    (node_span(paren), inner.text().to_string().trim().to_string())
}

/// Whether the operand is a single field, call, literal or template, which
/// abaplint's `Source` holds as one child.
fn single_operand(node: &SyntaxNode) -> bool {
    match node.kind() {
        // `-1` is an operator and a number to abaplint
        K::Literal => !node.text().to_string().trim_start().starts_with('-'),
        K::TemplateExpr => true,
        K::PathExpr => {
            let first = node
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| !t.kind().is_trivia());
            if first.is_some_and(|t| t.text().starts_with('-')) {
                return false;
            }
            // a method call followed by an attribute or component is more
            // than one part
            let mut after_call = false;
            for child in node.children_with_tokens() {
                match child.kind() {
                    K::ArgList => after_call = true,
                    K::Selector | K::Dash if after_call => return false,
                    _ => {}
                }
            }
            let name = node
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Ident)
                .map(|t| t.text().to_ascii_uppercase());
            !matches!(name.as_deref(), Some("BOOLC" | "XSDBOOL" | "BOOLX" | "BIT-SET"))
                || !node.children().any(|c| c.kind() == K::ArgList)
        }
        K::TableExpr => true,
        _ => {
            // a bare literal token is wrapped in no node
            false
        }
    }
}

/// Whether nothing follows the parenthesis in its arithmetic chain: abaplint
/// nests `a + ( b )` to the right, so only a last operand stands alone.
fn ends_chain(paren: &SyntaxNode) -> bool {
    let mut node = paren.clone();
    while let Some(parent) = node.parent() {
        if parent.kind() != K::BinaryExpr {
            return true;
        }
        let last = parent.children().last();
        if last.as_ref() != Some(&node) {
            return false;
        }
        node = parent;
    }
    true
}

impl Rule for ManyParentheses {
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
        let mut out = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind().is_statement()) {
            // abaplint does not parse `READ TABLE … WHERE`
            if (SQL_STATEMENTS.contains(&stmt.kind()) && stmt.kind() != K::SelectStmt)
                || stmt.kind() == K::ReadTableStmt
            {
                continue;
            }
            let nodes: Vec<SyntaxNode> = stmt.descendants().skip(1).collect();
            // conditions, without those inside another condition
            for node in &nodes {
                if !cond_like(node) || in_sql(node) {
                    continue;
                }
                if node.ancestors().skip(1).take_while(|a| a != &stmt).any(|a| cond_like(&a)) {
                    continue;
                }
                let component = is_component_cond(node) || node.parent().is_some_and(|p| is_for_where(&p));
                self.analyze_condition(node, component, &mut out);
            }
            // parentheses of conditions, without those inside others
            for node in &nodes {
                if !is_cond_paren(node) || in_sql(node) {
                    continue;
                }
                if node.ancestors().skip(1).take_while(|a| a != &stmt).any(|a| is_cond_paren(&a)) {
                    continue;
                }
                let Some(i) = inner(node) else { continue };
                if i.kind() == K::LogicalExpr {
                    continue;
                }
                out.push(Finding {
                    span: first_token_span(node),
                    message: "Too many parentheses, simple",
                    fix: Some(unwrap(node, &i)),
                });
            }
            match stmt.kind() {
                K::AssignmentStmt | K::MoveStmt => {
                    for node in &nodes {
                        if node.kind() != K::ParenExpr || is_cond(node) {
                            continue;
                        }
                        let parts = significant(node);
                        if parts.len() != 3 {
                            continue;
                        }
                        let Some(NodeOrToken::Node(i)) = parts.get(1) else { continue };
                        if !single_operand(i) || !ends_chain(node) {
                            continue;
                        }
                        out.push(Finding {
                            span: first_token_span(node),
                            message: "Too many parentheses",
                            fix: Some(unwrap(node, i)),
                        });
                    }
                }
                K::SelectStmt => {
                    let Some(into) = nodes.iter().find(|n| n.kind() == K::SqlInto) else { continue };
                    let tokens: Vec<_> = into
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .collect();
                    if tokens.get(1).is_some_and(|t| t.text() == "(")
                        && tokens.last().is_some_and(|t| t.text() == ")")
                        && !tokens.iter().any(|t| t.text() == ",")
                    {
                        out.push(Finding {
                            span: first_token_span(&stmt),
                            message: "Too many parentheses",
                            fix: None,
                        });
                    }
                }
                _ => {}
            }
        }
        for f in out {
            match f.fix {
                Some((span, text)) => cx.report_with_fix(
                    f.span,
                    f.message,
                    Fix {
                        title: "Remove the parentheses".into(),
                        edits: vec![TextEdit::replace(span, text)],
                        safe: true,
                    },
                ),
                None => cx.report(f.span, f.message),
            }
        }
    }
}

declare_rule!(ManyParentheses);
