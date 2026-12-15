//! `identical_conditions`: the same condition twice in `IF … ELSEIF`, in
//! the `WHEN`s of a `CASE` or in one logical expression, and comparisons
//! of a data object with itself.

use crate::util::{concat_node, has_syntax_errors, node_span, statement_span, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "identical_conditions",
    title: "Identical conditions",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports identical conditions in `IF … ELSEIF`, in the `WHEN`s of a `CASE` \
                  and in one logical expression, and comparisons of a data object with itself \
                  such as `a = a`. Conditions are compared as written, case included.",
    bad_example: "IF foo = bar OR 1 = a OR foo = bar.\nENDIF.\nCASE bar.\n  WHEN '1'.\n  WHEN 'A' OR '1'.\nENDCASE.\nIF ls_new-id = ls_new-id.\nENDIF.",
    good_example: "IF foo = bar OR 1 = a.\nENDIF.\nCASE bar.\n  WHEN '1'.\n  WHEN 'A'.\nENDCASE.\nIF ls_new-id = ls_old-id.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "self_comparison",
        description: "Report a comparison of an operand with itself, like `a = a` (default on).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IdenticalConditions {
    pub self_comparison: bool,
}

impl Default for IdenticalConditions {
    fn default() -> IdenticalConditions {
        IdenticalConditions { self_comparison: true }
    }
}

fn first_duplicate(items: &[String]) -> Option<&String> {
    items.iter().enumerate().find(|(i, x)| items[..*i].contains(x) || items[i + 1..].contains(x)).map(|(_, x)| x)
}

/// The condition of `IF`, `ELSEIF` or `WHILE`: the first child node.
fn condition(stmt: &SyntaxNode) -> Option<SyntaxNode> {
    stmt.children().next()
}

fn is_cond(kind: K) -> bool {
    matches!(kind, K::LogicalExpr | K::ComparisonExpr | K::NotExpr)
}

fn prev_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.siblings_with_tokens(rowan::Direction::Prev)
        .skip(1)
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
}

/// A condition of `WHERE` (internal tables, SQL) or inside SQL: abaplint
/// parses those as other expressions.
fn is_other_cond(node: &SyntaxNode) -> bool {
    node.ancestors().take_while(|n| !n.kind().is_statement()).any(|n| {
        matches!(
            n.kind(),
            K::SqlSelect | K::SqlSource | K::SqlJoin | K::SqlCase | K::SqlField | K::SqlFunc
        ) || (is_cond(n.kind()) || n.kind() == K::ParenExpr)
            && prev_token(&n).is_some_and(|t| t.text().eq_ignore_ascii_case("WHERE"))
    })
}

/// The operands and operators of a logical expression, nested ones of the
/// same level (not in parentheses) flattened.
fn flatten(node: &SyntaxNode, operands: &mut Vec<SyntaxNode>, operators: &mut Vec<String>) {
    for child in node.children_with_tokens() {
        match child {
            rowan::NodeOrToken::Node(n) if n.kind() == K::LogicalExpr => flatten(&n, operands, operators),
            rowan::NodeOrToken::Node(n) => operands.push(n),
            rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                operators.push(t.text().to_ascii_uppercase())
            }
            _ => {}
        }
    }
}

/// Tokens in upper case, literals and string templates as written.
fn normalized(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .map(|t| match t.kind() {
            K::CharLiteral
            | K::StringLiteral
            | K::TemplateFull
            | K::TemplateHead
            | K::TemplateMiddle
            | K::TemplateTail => t.text().to_string(),
            _ => t.text().to_ascii_uppercase(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The operand as a data object without calls, or `None`.
fn data_object(node: &SyntaxNode) -> Option<String> {
    if node.kind() != K::PathExpr
        || node.descendants().any(|n| matches!(n.kind(), K::ArgList | K::ConstructorExpr))
    {
        return None;
    }
    Some(normalized(node))
}

fn self_value(operator: &str) -> Option<bool> {
    match operator {
        "=" | "EQ" | "<=" | "=<" | "LE" | ">=" | "=>" | "GE" => Some(true),
        "<>" | "><" | "NE" | "<" | "LT" | ">" | "GT" => Some(false),
        _ => None,
    }
}

impl IdenticalConditions {
    fn self_comparisons(&self, file: &SourceFile, out: &mut Vec<(Span, String)>) {
        for stmt in file.statements() {
            if stmt.kind() == K::AssertStmt {
                continue;
            }
            for cmp in stmt.syntax().descendants().filter(|n| n.kind() == K::ComparisonExpr) {
                if is_other_cond(&cmp) {
                    continue;
                }
                let parts: Vec<_> = cmp.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                let [left, op, right] = parts.as_slice() else { continue };
                let (Some(left), Some(right)) = (left.as_node(), right.as_node()) else { continue };
                let Some(op) = op.as_token() else { continue };
                let Some(value) = self_value(&op.text().to_ascii_uppercase()) else { continue };
                let Some(l) = data_object(left) else { continue };
                if Some(l) != data_object(right) {
                    continue;
                }
                let mut outer = cmp.clone();
                let mut negated = false;
                while let Some(p) = outer.parent().filter(|p| p.kind() == K::NotExpr) {
                    negated = !negated;
                    outer = p;
                }
                let result = if value != negated { "true" } else { "false" };
                out.push((
                    node_span(&outer),
                    format!("Comparison is always {result}, {} is compared with itself", concat_node(left)),
                ));
            }
        }
    }
}

impl Rule for IdenticalConditions {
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
        let mut out: Vec<(Span, String)> = Vec::new();
        let msg = |d: &str| format!("Identical conditions: {d}");
        for node in file.syntax().descendants() {
            match node.kind() {
                // abaplint looks only at the outermost IF and CASE
                // (`findAllStructures` does not descend into a match).
                K::IfBlock if !node.ancestors().skip(1).any(|a| a.kind() == K::IfBlock) => {
                    let Some(if_stmt) = node.children().find(|n| n.kind() == K::IfStmt) else { continue };
                    let mut conds: Vec<String> = condition(&if_stmt).iter().map(concat_node).collect();
                    for clause in node.children().filter(|n| n.kind() == K::ElseIfClause) {
                        if let Some(c) = clause
                            .children()
                            .find(|n| n.kind() == K::ElseIfStmt)
                            .and_then(|s| condition(&s))
                        {
                            conds.push(concat_node(&c));
                        }
                    }
                    if let (Some(d), Some(s)) = (first_duplicate(&conds), Statement::cast(if_stmt)) {
                        out.push((statement_span(&s), msg(d)));
                    }
                }
                K::CaseBlock
                    if !is_case_type(&node)
                        && !node.ancestors().skip(1).any(|a| a.kind() == K::CaseBlock && !is_case_type(&a)) =>
                {
                    let Some(case) = node.children().find(|n| n.kind() == K::CaseStmt).and_then(Statement::cast)
                    else {
                        continue;
                    };
                    let conds: Vec<String> = node
                        .children()
                        .filter(|n| n.kind() == K::WhenClause)
                        .filter_map(|w| w.children().find(|n| n.kind() == K::WhenStmt))
                        .flat_map(|w| w.children_with_tokens().collect::<Vec<_>>())
                        .filter_map(|e| match e {
                            rowan::NodeOrToken::Node(n) => Some(concat_node(&n)),
                            rowan::NodeOrToken::Token(t) => {
                                let k = t.kind();
                                (!k.is_trivia()
                                    && !k.is_comment()
                                    && !matches!(k, K::Keyword | K::Period | K::Comma | K::Pragma))
                                .then(|| t.text().to_string())
                            }
                        })
                        .collect();
                    if let Some(d) = first_duplicate(&conds) {
                        out.push((statement_span(&case), msg(d)));
                    }
                }
                K::LogicalExpr => {
                    if in_cond(&node) || is_other_cond(&node) {
                        continue;
                    }
                    let mut operands = Vec::new();
                    let mut operators = Vec::new();
                    flatten(&node, &mut operands, &mut operators);
                    if operators.iter().any(|o| *o != operators[0]) {
                        continue;
                    }
                    let conds: Vec<String> = operands.iter().map(concat_node).collect();
                    if let (Some(d), Some(first)) = (
                        first_duplicate(&conds),
                        node.descendants_with_tokens().filter_map(|e| e.into_token()).find(|t| !t.kind().is_trivia()),
                    ) {
                        out.push((token_span(&first), msg(d)));
                    }
                }
                _ => {}
            }
        }
        if self.self_comparison {
            self.self_comparisons(file, &mut out);
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

/// Whether the block is a `CASE TYPE OF`.
fn is_case_type(block: &SyntaxNode) -> bool {
    block.children().any(|n| n.kind() == K::CaseTypeStmt)
}

/// Whether the node lies inside another condition (in parentheses or as an
/// argument): abaplint looks only at the outermost condition.
fn in_cond(node: &SyntaxNode) -> bool {
    node.ancestors()
        .skip(1)
        .take_while(|n| !n.kind().is_statement())
        .any(|n| is_cond(n.kind()))
}

declare_rule!(IdenticalConditions);
