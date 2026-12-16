//! `sequential_read_sorted`: reads of a sorted table whose condition does
//! not fix the first key component, so every line is read.

use crate::util::{node_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::{TableKey, TableKind, Type};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sequential_read_sorted",
    title: "Sequential read on sorted table",
    group: Group::Performance,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "A sorted table is read with a binary search only when the condition fixes an \
                  initial part of its key. Reports `LOOP AT ... WHERE`, `DELETE ... WHERE`, \
                  `MODIFY ... WHERE`, `READ TABLE ... WITH KEY` and table expressions \
                  `itab[ comp = ... ]` on a table statically known as sorted with explicit key \
                  components, using the primary key, when the first key component is not \
                  compared with `=`, `EQ` or `IS INITIAL` in a part of the condition joined by \
                  `AND`. Suppress with `\"#EC CI_SORTSEQ` on a row of the statement.",
    bad_example: "DATA lt_sorted TYPE SORTED TABLE OF ty_row WITH UNIQUE KEY id.\nLOOP AT lt_sorted INTO DATA(ls_row) WHERE name = 'X'.\nENDLOOP.",
    good_example: "LOOP AT lt_sorted INTO DATA(ls_row) WHERE id = lv_id.\nENDLOOP.",
    pragma: None,
    pseudo_comment: Some("CI_SORTSEQ"),
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SequentialReadSorted {}

fn words(node: &SyntaxNode) -> Vec<String> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn compact(node: &SyntaxNode) -> String {
    node.text().to_string().split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_uppercase()
}

/// The text of tokens as abaplint concatenates them.
fn concat(nodes: &[NodeOrToken<SyntaxNode, kirigami_parser::abap::SyntaxToken>]) -> String {
    let tokens: Vec<_> = nodes
        .iter()
        .flat_map(|e| match e {
            NodeOrToken::Token(t) => vec![t.clone()],
            NodeOrToken::Node(n) => n
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .filter(|t| !t.kind().is_trivia())
                .collect(),
        })
        .filter(|t| !t.kind().is_trivia())
        .collect();
    crate::util::join_tokens(&tokens)
}

/// `NOT`s in front: the comparison and the count.
fn strip_not(node: &SyntaxNode) -> (SyntaxNode, usize) {
    let mut n = node.clone();
    let mut count = 0;
    while n.kind() == K::NotExpr {
        let Some(inner) = n.children().next() else { break };
        count += 1;
        n = inner;
    }
    (n, count)
}

/// The condition fixes the component: `comp = ...`, `comp EQ ...` or
/// `comp IS INITIAL` in a part joined by `AND`.
fn has_key_compare(cond: &SyntaxNode, component: &str) -> bool {
    let parts: Vec<SyntaxNode> = if cond.kind() == K::LogicalExpr {
        if words(cond).iter().any(|w| w == "OR") {
            return false;
        }
        cond.children().collect()
    } else {
        vec![cond.clone()]
    };
    for part in parts {
        let (inner, nots) = strip_not(&part);
        if nots % 2 == 1 {
            continue;
        }
        match inner.kind() {
            K::ComparisonExpr => {
                let text = compact(&inner);
                if text.starts_with(&format!("{component} = "))
                    || text.starts_with(&format!("{component} EQ "))
                    || text == format!("{component} IS INITIAL")
                {
                    return true;
                }
            }
            K::ParenExpr => {
                if let Some(sub) = inner.children().next()
                    && has_key_compare(&sub, component)
                {
                    return true;
                }
            }
            K::LogicalExpr if nots == 0 && part.kind() == K::LogicalExpr => {
                // `a AND b` nested by precedence
                if has_key_compare(&inner, component) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// The first component of the primary key of a sorted table with explicit
/// key components.
fn first_key_component(ty: &Type) -> Option<String> {
    let Type::Table(t) = ty else { return None };
    if t.kind != TableKind::Sorted || ty.is_generic() {
        return None;
    }
    match &t.key {
        TableKey::Components { names, .. } => names.first().map(|n| n.to_ascii_uppercase()),
        TableKey::TableLine { .. } => Some("TABLE_LINE".to_string()),
        _ => None,
    }
}

fn message(name: &str, first: &str) -> String {
    format!(
        "Sequential read on sorted table {name}, the first key component {first} is not compared with =, \
         add it to the condition or \"#EC CI_SORTSEQ"
    )
}

/// `USING KEY` names only the primary key.
fn uses_primary_key(statement: &SyntaxNode) -> bool {
    let tokens: Vec<_> = statement
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect();
    let Some(i) = tokens
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("USING")))
    else {
        return true;
    };
    match tokens.get(i + 2) {
        Some(NodeOrToken::Node(n)) => n.text().to_string().trim().eq_ignore_ascii_case("PRIMARY_KEY"),
        Some(NodeOrToken::Token(t)) => t.text().eq_ignore_ascii_case("PRIMARY_KEY"),
        None => false,
    }
}

fn check_where(statement: &SyntaxNode, ft: &FileTyper<'_, '_>, out: &mut Vec<(Span, String)>) {
    let elements: Vec<_> = statement
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect();
    let Some(w) = elements
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("WHERE")))
    else {
        return;
    };
    let Some(NodeOrToken::Node(cond)) = elements.get(w + 1) else { return };
    // a dynamic condition: `WHERE (cond)`
    let dynamic = cond.kind() == K::Dynamic
        || (cond.kind() == K::ParenExpr
            && !cond
                .children()
                .any(|c| matches!(c.kind(), K::ComparisonExpr | K::LogicalExpr | K::NotExpr | K::ParenExpr)));
    if dynamic {
        return;
    }
    if !uses_primary_key(statement) {
        return;
    }
    let table = if statement.kind() == K::LoopStmt {
        let at = elements
            .iter()
            .position(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("AT")));
        at.and_then(|i| elements.get(i + 1)).and_then(|e| e.as_node().cloned())
    } else {
        statement.children().find(|n| n.kind() == K::PathExpr)
    };
    let Some(table) = table.filter(|t| t.kind() == K::PathExpr) else { return };
    let upper = words(statement);
    if statement.kind() != K::ModifyInternalStmt && upper.iter().any(|w| w == "FROM" || w == "TO") {
        // an index range
        return;
    }
    if let Some(first) = first_key_component(&ft.type_of(&table))
        && !has_key_compare(cond, &first)
    {
        out.push((node_span(statement), message(&concat(&[NodeOrToken::Node(table.clone())]), &first)));
    }
}

fn check_read_table(statement: &SyntaxNode, ft: &FileTyper<'_, '_>, out: &mut Vec<(Span, String)>) {
    let elements: Vec<_> = statement
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect();
    let upper = words(statement);
    let with_key = upper.windows(2).any(|w| w[0] == "WITH" && w[1] == "KEY");
    if !with_key || upper.iter().any(|w| w == "COMPONENTS" || w == "BINARY") {
        return;
    }
    let Some(key) = elements.iter().position(|e| {
        e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("KEY"))
    }) else {
        return;
    };
    // `WITH KEY name`: a named key is not the free key
    let Some(table) = statement.children().find(|n| n.kind() == K::PathExpr) else { return };
    let mut names = Vec::new();
    let mut dynamic = false;
    let mut i = key + 1;
    while i < elements.len() {
        match &elements[i] {
            NodeOrToken::Node(n) if n.kind() == K::Dynamic => dynamic = true,
            NodeOrToken::Node(n)
                if matches!(n.kind(), K::PathExpr | K::ParenExpr)
                    && elements.get(i + 1).is_some_and(|e| e.as_token().is_some_and(|t| t.text() == "=" || t.text().eq_ignore_ascii_case("EQ"))) =>
            {
                if n.kind() == K::ParenExpr {
                    dynamic = true;
                }
                names.push(compact(n).replace(' ', ""));
                i += 2;
            }
            NodeOrToken::Token(t)
                if t.kind() == K::Keyword
                    && matches!(t.text().to_ascii_uppercase().as_str(), "INTO" | "ASSIGNING" | "REFERENCE" | "TRANSPORTING")
                    && i > key + 1 =>
            {
                break;
            }
            _ => {}
        }
        i += 1;
    }
    if names.is_empty() && !dynamic {
        return;
    }
    if let Some(first) = first_key_component(&ft.type_of(&table))
        && !dynamic
        && !names.contains(&first)
    {
        out.push((node_span(statement), message(&concat(&[NodeOrToken::Node(table.clone())]), &first)));
    }
}

fn check_table_expressions(statement: &SyntaxNode, ft: &FileTyper<'_, '_>, out: &mut Vec<(Span, String)>) {
    for expr in statement.descendants().filter(|n| n.kind() == K::TableExpr) {
        let Some(path) = expr.parent().filter(|p| p.kind() == K::PathExpr) else { continue };
        let inner: Vec<_> = expr.children().collect();
        // a free key: only named components
        if inner.is_empty() || !inner.iter().all(|n| n.kind() == K::NamedArg) {
            continue;
        }
        if expr
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| t.text().eq_ignore_ascii_case("KEY"))
        {
            continue;
        }
        let elements: Vec<_> = path.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
        let Some(index) = elements.iter().position(|e| e.as_node() == Some(&expr)) else { continue };
        let first = first_key_component(&ft.path_prefix_type(&path, index));
        let Some(first) = first else { continue };
        let dynamic = inner.iter().any(|n| n.descendants().any(|d| d.kind() == K::Dynamic));
        let names: Vec<String> = inner
            .iter()
            .filter_map(|n| n.children().next())
            .map(|n| compact(&n).replace(' ', ""))
            .collect();
        if !dynamic && !names.contains(&first) {
            out.push((node_span(statement), message(&concat(&elements[..index]), &first)));
        }
    }
}

impl Rule for SequentialReadSorted {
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
        let root = file.syntax();
        let lines = cx.file.lines;
        // rows with the pseudo comment
        let rows: std::collections::HashSet<usize> = root
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind().is_comment() && t.text().to_ascii_uppercase().contains("EC CI_SORTSEQ"))
            .map(|t| lines.line_of(u32::from(t.text_range().start())))
            .collect();
        let found = with_file_typer(cx, file, |ft| {
            let mut found = Vec::new();
            for statement in root.descendants().filter(|n| n.kind().is_statement()) {
                if Statement::cast(statement.clone()).is_none() {
                    continue;
                }
                let kind = statement.kind();
                let tables = statement.descendants().any(|n| n.kind() == K::TableExpr);
                let is_where = matches!(kind, K::LoopStmt | K::DeleteInternalStmt | K::ModifyInternalStmt);
                if !is_where && kind != K::ReadTableStmt && !tables {
                    continue;
                }
                let span = node_span(&statement);
                let (first, last) = (lines.line_of(span.start), lines.line_of(span.end));
                if (first..=last).any(|r| rows.contains(&r)) {
                    continue;
                }
                let mut here = Vec::new();
                if is_where {
                    check_where(&statement, ft, &mut here);
                } else if kind == K::ReadTableStmt {
                    check_read_table(&statement, ft, &mut here);
                }
                check_table_expressions(&statement, ft, &mut here);
                found.extend(here);
            }
            found
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(SequentialReadSorted);
