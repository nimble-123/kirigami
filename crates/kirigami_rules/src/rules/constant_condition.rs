//! `constant_condition`: conditions whose result is known.

use crate::flow::{
    FoldCandidate, Predicate, Procedure, Variable, fold_findings, fold_if, if_structure, initial_declaration,
    object_supported, plain_clear, plain_move, simple_predicate, single_field, split_comparison,
};
use crate::util::{delete_statement, node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::SourceFile;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::info::FileInfo;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "constant_condition",
    title: "Constant condition",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `IF`/`ELSEIF` conditions whose result is known: `v IS INITIAL` or \
                  `v IS BOUND` for a local variable that is declared initial and only cleared, \
                  `c = 'A'` for an inline `DATA(c) = 'A'.` read only there, and with \
                  `exclusive_values` `x <> 'A' OR x <> 'B'` (always true) and \
                  `x = 'A' AND x = 'B'` (always false). The fix removes the branches that never \
                  run, unless they declare data used elsewhere. Objects with syntax errors or \
                  macros and procedures with dynamic parts are not checked.",
    bad_example: "DATA lv_error TYPE abap_bool.\nIF lv_error IS NOT INITIAL.\n  RETURN.\nENDIF.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "exclusive_values",
        description: "Report `x <> a OR x <> b` and `x = a AND x = b` for different character values.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConstantCondition {
    pub exclusive_values: bool,
}

impl Default for ConstantCondition {
    fn default() -> Self {
        ConstantCondition { exclusive_values: true }
    }
}

fn text_literal(text: &str) -> Option<String> {
    (text.len() >= 2 && text.starts_with('\'') && text.ends_with('\''))
        .then(|| text[1..text.len() - 1].replace("''", "'"))
}

pub(crate) fn same_characters(a: &str, b: &str) -> bool {
    a.trim_end_matches(' ') == b.trim_end_matches(' ')
}

/// The single token of an operand.
fn single_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    let mut tokens = node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia());
    let first = tokens.next()?;
    tokens.next().is_none().then_some(first)
}

/// The value of a character literal or a built-in character constant.
pub(crate) fn character_constant(source: &SyntaxNode) -> Option<String> {
    let token = single_token(source)?;
    match token.kind() {
        K::CharLiteral => text_literal(token.text()),
        K::Ident if source.kind() == K::PathExpr => match token.text().to_ascii_uppercase().as_str() {
            "ABAP_TRUE" => Some("X".to_string()),
            "ABAP_UNDEFINED" => Some("-".to_string()),
            "ABAP_FALSE" | "SPACE" => Some(String::new()),
            _ => None,
        },
        _ => None,
    }
}

/// The value of a character constant of the file: `CONSTANTS c TYPE c
/// LENGTH n VALUE '…'`, cut to its length.
pub(crate) fn constant_value(ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>, source: &SyntaxNode) -> Option<String> {
    if source.kind() != K::PathExpr {
        return None;
    }
    let tokens: Vec<SyntaxToken> = source
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .map(NodeOrToken::into_token)
        .collect::<Option<_>>()?;
    let info = ft.typer.registry.info(ft.file);
    let decl = match tokens.as_slice() {
        [t] if t.kind() == K::Ident => info
            .symbols
            .decls
            .iter()
            .find(|d| d.refs.contains(&crate::util::token_span(t)))?,
        [c, sep, t] if sep.text() == "=>" => {
            let (file, d) = ft.typer.member(c.text(), t.text(), false)?;
            if file != ft.file {
                return None;
            }
            d
        }
        _ => return None,
    };
    if decl.kind != kirigami_semantic::symbols::DeclKind::Constant {
        return None;
    }
    let Type::Char(length) = ft.decl_type(decl) else { return None };
    let range = rowan::TextRange::new(decl.span.start.into(), decl.span.end.into());
    let declaration = ft
        .root
        .covering_element(range)
        .ancestors()
        .find(|n| n.kind() == K::Declaration)?;
    let elements: Vec<_> = declaration.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    let i = elements
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE")))?;
    let literal = elements.get(i + 1)?.as_node().filter(|n| n.kind() == K::Literal)?;
    let token = single_token(literal)?;
    if token.kind() != K::CharLiteral {
        return None;
    }
    let text = text_literal(token.text())?;
    Some(text.chars().take(length as usize).collect())
}

fn is_operand(source: &SyntaxNode, token: &SyntaxToken) -> bool {
    source.kind() == K::PathExpr && single_field(source).is_some_and(|t| &t == token)
}

impl ConstantCondition {
    fn initial_variable(
        &self,
        p: &Procedure<'_>,
        v: &Variable<'_>,
        text: &str,
        info: &FileInfo,
        name: &str,
        out: &mut Vec<FoldCandidate>,
    ) {
        if v.escapes()
            || v.writes()
                .any(|w| plain_clear(&p.statements[w.statement].node).is_none_or(|t| t != w.token))
        {
            return;
        }
        for read in v.reads() {
            let statement = &p.statements[read.statement].node;
            let result = match simple_predicate(statement) {
                Some(Predicate::Initial { left, negated }) if is_operand(&left, &read.token) => !negated,
                Some(Predicate::Bound { left, negated }) if is_operand(&left, &read.token) => negated,
                _ => continue,
            };
            let Some(structure) = if_structure(statement) else { continue };
            let Some(edits) = fold_if(text, info, &structure, statement, result) else { continue };
            out.push(FoldCandidate {
                structure,
                statement: statement.clone(),
                message: format!("Condition is always {result}, {name} is never changed"),
                edits,
            });
        }
    }

    /// `DATA(c) = 'A'. IF c = 'A'.`
    #[allow(clippy::too_many_arguments)]
    fn constant_variable(
        &self,
        p: &Procedure<'_>,
        v: &Variable<'_>,
        text: &str,
        info: &FileInfo,
        name: &str,
        ty: &Type,
        out: &mut Vec<FoldCandidate>,
    ) {
        let declaration = &p.statements[v.declaration].node;
        let Some((target, operator, source)) = plain_move(declaration) else { return };
        let [read] = v.occurrences.as_slice() else { return };
        if operator != "="
            || target.kind() != K::InlineDecl
            || !matches!(ty, Type::Char(_))
            || read.kind != crate::flow::Kind::Read
            || !p.dominates(v.declaration, read.statement)
        {
            return;
        }
        let Some(value) = character_constant(&source) else { return };
        let statement = &p.statements[read.statement].node;
        let result = match simple_predicate(statement) {
            Some(Predicate::Initial { left, negated }) if is_operand(&left, &read.token) => {
                same_characters(&value, "") != negated
            }
            Some(Predicate::Equal { left, right, negated }) => {
                let other = if is_operand(&left, &read.token) {
                    right
                } else if is_operand(&right, &read.token) {
                    left
                } else {
                    return;
                };
                let Some(compared) = character_constant(&other) else { return };
                same_characters(&value, &compared) != negated
            }
            _ => return,
        };
        let Some(structure) = if_structure(statement) else { return };
        let Some(mut edits) = fold_if(text, info, &structure, statement, result) else { return };
        edits.push(delete_statement(text, node_span(declaration)));
        out.push(FoldCandidate {
            structure,
            statement: statement.clone(),
            message: format!("Condition is always {result}, {name} is constant"),
            edits,
        });
    }
}

/// `x <> a OR x <> b`, `x = a AND x = b`
fn exclusive_values(
    block: &SyntaxNode,
    ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>,
    out: &mut Vec<(Span, String)>,
) {
    for cond in block.descendants().filter(|n| n.kind() == K::LogicalExpr) {
        if cond.parent().is_some_and(|p| p.kind() == K::LogicalExpr)
            || cond.children().any(|c| c.kind() == K::LogicalExpr)
            || cond.ancestors().any(|a| a.kind() == K::AssertStmt)
            || cond.descendants().any(|n| n.kind() == K::ArgList)
        {
            continue;
        }
        let operators: Vec<String> = cond
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind() == K::Keyword)
            .map(|t| t.text().to_ascii_uppercase())
            .collect();
        let Some(operator) = operators.first() else { continue };
        if !matches!(operator.as_str(), "OR" | "AND") || operators.iter().any(|o| o != operator) {
            continue;
        }
        let and = operator == "AND";
        // subject, value, comparison, constant
        let mut seen: Vec<(String, String, SyntaxNode, SyntaxNode)> = Vec::new();
        for child in cond.children() {
            let Some((left, op, right, negated)) = split_comparison(&child) else { continue };
            let equal = match op.as_str() {
                "=" | "EQ" => true,
                "<>" | "><" | "NE" => false,
                _ => continue,
            };
            let mut comparison = None;
            for (subject, constant) in [(&left, &right), (&right, &left)] {
                let Some(value) = character_constant(constant).or_else(|| constant_value(ft, constant)) else { continue };
                if !crate::flow::plain_target(subject) {
                    continue;
                }
                let ty = ft.type_of(subject);
                if matches!(ty, Type::Char(_) | Type::CGeneric | Type::String) {
                    let words: Vec<String> = subject
                        .descendants_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .filter(|t| !t.kind().is_trivia())
                        .map(|t| t.text().to_ascii_uppercase())
                        .collect();
                    comparison = Some((words.join(" "), value, equal != negated, subject.clone(), constant.clone()));
                    break;
                }
            }
            let Some((subject, value, eq, subject_node, constant)) = comparison else { continue };
            if eq != and {
                continue;
            }
            if let Some(other) = seen.iter().find(|s| s.0 == subject && !same_characters(&s.1, &value)) {
                let span = Span::new(node_span(&other.2).start, node_span(&child).end);
                let message = format!(
                    "Condition is always {}, {} cannot be both {} and {}",
                    !and,
                    subject_node.text().to_string().trim(),
                    other.3.text().to_string().trim(),
                    constant.text().to_string().trim()
                );
                out.push((span, message));
                break;
            }
            seen.push((subject, value, child.clone(), constant));
        }
    }
}

impl Rule for ConstantCondition {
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
        let info = cx.registry.info(cx.file.id);
        if info.symbols.decls.is_empty() || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let (folds, exclusive) = with_file_typer(cx, file, |ft| {
            let mut folds = Vec::new();
            let mut exclusive = Vec::new();
            for p in Procedure::all(file, info) {
                if self.exclusive_values {
                    exclusive_values(&p.block, ft, &mut exclusive);
                }
                if !p.supported {
                    continue;
                }
                let mut candidates = Vec::new();
                for v in &p.locals {
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    if initial_declaration(&p, v).is_some() {
                        self.initial_variable(&p, v, text, info, name, &mut candidates);
                    } else if v.inline {
                        let ty = ft.decl_type(v.decl);
                        self.constant_variable(&p, v, text, info, name, &ty, &mut candidates);
                    }
                }
                folds.extend(fold_findings(candidates));
            }
            (folds, exclusive)
        });
        for (span, message) in exclusive {
            cx.report(span, message);
        }
        for (span, message, edits) in folds {
            match edits {
                Some(edits) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Remove the branches that never run".to_string(),
                        edits,
                        safe: false,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(ConstantCondition);
