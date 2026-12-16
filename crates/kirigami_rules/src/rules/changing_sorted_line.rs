//! `changing_sorted_line`: the line of a sorted or hashed table passed to a
//! `CHANGING` parameter.

use crate::flow::plain_target;
use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::{TableKind, Type};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static META: Meta = Meta {
    id: "changing_sorted_line",
    title: "Line of a sorted or hashed table passed to CHANGING",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports a field symbol on a whole line of a sorted or hashed table, passed to a \
                  `CHANGING` parameter of a method: the line is write-protected and the call fails \
                  at runtime. Only field symbols assigned in the same procedure by `READ TABLE … \
                  ASSIGNING`, `LOOP AT … ASSIGNING`, `INSERT … INTO TABLE … ASSIGNING` and \
                  `ASSIGN itab[ … ] TO` are checked.",
    bad_example: "READ TABLE lt_sum WITH TABLE KEY app = lv_app ASSIGNING FIELD-SYMBOL(<sum>).\nadd( CHANGING cs_sum = <sum> ).",
    good_example: "READ TABLE lt_sum WITH TABLE KEY app = lv_app INTO DATA(ls_sum).\nadd( CHANGING cs_sum = ls_sum ).\nMODIFY TABLE lt_sum FROM ls_sum.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChangingSortedLine {}

fn significant(node: &SyntaxNode) -> Vec<NodeOrToken<SyntaxNode, SyntaxToken>> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

/// A field symbol on its own: `<fs>` or `FIELD-SYMBOL(<fs>)`.
fn field_symbol(node: &SyntaxNode) -> Option<SyntaxToken> {
    let tokens: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Ident)
        .collect();
    let [t] = tokens.as_slice() else { return None };
    (t.text().starts_with('<') && matches!(node.kind(), K::PathExpr | K::InlineDecl)).then(|| t.clone())
}

/// The operand right after a keyword.
fn after_keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxNode> {
    let parts = significant(node);
    let i = parts
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word)))?;
    parts.get(i + 1)?.as_node().cloned()
}

fn sorted_or_hashed(ft: &FileTyper<'_, '_>, table: &SyntaxNode) -> bool {
    matches!(ft.type_of(table), Type::Table(t) if matches!(t.kind, TableKind::Sorted | TableKind::Hashed))
}

/// The field symbol a statement assigns, and the sorted or hashed table
/// whose whole line it points to.
fn assigned(ft: &FileTyper<'_, '_>, node: &SyntaxNode) -> Option<(String, Option<String>)> {
    let fs_node = match node.kind() {
        K::UnassignStmt => node.children().find(|c| c.kind() == K::PathExpr),
        K::AssignStmt => after_keyword(node, "TO"),
        _ => after_keyword(node, "ASSIGNING"),
    }?;
    let fs = field_symbol(&fs_node)?.text().to_ascii_uppercase();
    let plain = |n: &SyntaxNode| (plain_target(n) && sorted_or_hashed(ft, n)).then(|| n.text().to_string().trim().to_string());
    let table = match node.kind() {
        K::ReadTableStmt => node.children().next().filter(|n| n.kind() == K::PathExpr).and_then(|n| plain(&n)),
        K::LoopStmt => after_keyword(node, "AT").and_then(|n| plain(&n)),
        K::InsertInternalStmt => after_keyword(node, "TABLE").and_then(|n| plain(&n)),
        K::AssignStmt => node.children().find(|c| c.kind() == K::PathExpr).and_then(|source| {
            // `itab[ … ]`: the chain before the table expression
            let parts = significant(&source);
            let (last, before) = parts.split_last()?;
            if last.as_node().is_none_or(|n| n.kind() != K::TableExpr)
                || before.iter().any(|e| e.as_node().is_some())
                || before.is_empty()
            {
                return None;
            }
            let names: Vec<SyntaxToken> = before.iter().filter_map(|e| e.as_token().cloned()).collect();
            let mut expect_name = true;
            for t in &names {
                match (expect_name, t.kind(), t.text()) {
                    (true, K::Ident, _) => expect_name = false,
                    (false, _, "-" | "->" | "=>") => expect_name = true,
                    _ => return None,
                }
            }
            let ty = ft.path_prefix_type(&source, before.len());
            matches!(ty, Type::Table(t) if matches!(t.kind, TableKind::Sorted | TableKind::Hashed))
                .then(|| names.iter().map(|t| t.text()).collect::<String>())
        }),
        _ => None,
    };
    Some((fs, table))
}

/// The field symbols passed to `CHANGING` of a method call: the token and
/// the parameter name.
fn changing_arguments(node: &SyntaxNode) -> Vec<(SyntaxToken, String)> {
    let mut out = Vec::new();
    for group in node.descendants().filter(|d| d.kind() == K::ParamGroup) {
        let in_method_call = group.parent().is_some_and(|p| {
            p.kind() == K::ArgList || p.kind() == K::CallMethodStmt
        });
        if !in_method_call || !group.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("CHANGING")) {
            continue;
        }
        for arg in group.children().filter(|c| c.kind() == K::NamedArg) {
            let parts = significant(&arg);
            let (Some(NodeOrToken::Token(name)), Some(NodeOrToken::Node(value))) = (parts.first(), parts.last()) else {
                continue;
            };
            if value.kind() == K::PathExpr
                && let Some(fs) = field_symbol(value)
            {
                out.push((fs, name.text().to_string()));
            }
        }
    }
    out
}

impl Rule for ChangingSortedLine {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF")
            || !file.syntax().descendants().any(|d| d.kind() == K::ParamGroup)
        {
            return;
        }
        let statements: Vec<Statement> = file.statements().collect();
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            let mut lines: Option<HashMap<String, String>> = None;
            for s in &statements {
                let node = s.syntax();
                match node.kind() {
                    K::MethodStmt | K::FormStmt | K::FunctionStmt => {
                        lines = Some(HashMap::new());
                        continue;
                    }
                    K::EndMethodStmt | K::EndFormStmt | K::EndFunctionStmt => {
                        lines = None;
                        continue;
                    }
                    _ => {}
                }
                let Some(lines) = lines.as_mut() else { continue };
                for (fs, parameter) in changing_arguments(node) {
                    let Some(table) = lines.get(&fs.text().to_ascii_uppercase()) else { continue };
                    let ty = ft.variable(fs.text(), node);
                    if ty.is_generic() {
                        continue;
                    }
                    out.push((
                        token_span(&fs),
                        format!(
                            "Line of sorted or hashed table {table} passed to CHANGING {parameter} is write-protected, \
                             the call fails at runtime. Use a work area and MODIFY TABLE ... FROM, or pass only non-key fields"
                        ),
                    ));
                }
                if let Some((fs, table)) = assigned(ft, node) {
                    match table {
                        Some(t) => {
                            lines.insert(fs, t);
                        }
                        None => {
                            lines.remove(&fs);
                        }
                    }
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(ChangingSortedLine);
