//! `sort_required`: `BINARY SEARCH` or `DELETE ADJACENT DUPLICATES` on a
//! local table that is not sorted by the key fields.

use crate::flow::statement_targets;
use crate::util::{ends_loop, starts_loop, statement_span, with_file_typer, write_targets};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::exprtype::place_of;
use kirigami_semantic::symbols::DeclKind;
use kirigami_semantic::types::{TableKey, TableKind, TableType, Type};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sort_required",
    title: "BINARY SEARCH or DELETE ADJACENT DUPLICATES without a matching SORT",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `READ TABLE … WITH KEY … BINARY SEARCH` and `DELETE ADJACENT DUPLICATES \
                  … COMPARING` on a standard table declared with `DATA` in the procedure, when the \
                  last `SORT` before is not by the key fields (for `BINARY SEARCH` the first sort \
                  fields in key order and ascending), or when there is no `SORT` and the table is \
                  filled by a `SELECT` without `ORDER BY`. Tables that can get sorted rows from \
                  elsewhere after the `SORT` are not reported.",
    bad_example: "SORT lt_titles BY id.\nDELETE ADJACENT DUPLICATES FROM lt_titles COMPARING spras id.",
    good_example: "SORT lt_titles BY spras id.\nDELETE ADJACENT DUPLICATES FROM lt_titles COMPARING spras id.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "binary_search",
            description: "Check `READ TABLE … WITH KEY … BINARY SEARCH`.",
        },
        OptionDoc {
            name: "adjacent_duplicates",
            description: "Check `DELETE ADJACENT DUPLICATES … COMPARING`.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SortRequired {
    pub binary_search: bool,
    pub adjacent_duplicates: bool,
}

impl Default for SortRequired {
    fn default() -> Self {
        SortRequired {
            binary_search: true,
            adjacent_duplicates: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Unordered,
    None,
    Unknown,
}

struct SortField {
    name: String,
    descending: bool,
}

fn keywords(node: &SyntaxNode) -> Vec<String> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn compact(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn starts_procedure(s: &Statement) -> bool {
    matches!(s.kind(), K::MethodStmt | K::FormStmt | K::FunctionStmt | K::ModuleStmt)
}

fn ends_procedure(s: &Statement) -> bool {
    matches!(s.kind(), K::EndMethodStmt | K::EndFormStmt | K::EndFunctionStmt | K::EndModuleStmt)
}

fn procedure_start(index: usize, statements: &[Statement]) -> Option<usize> {
    for i in (0..index).rev() {
        if starts_procedure(&statements[i]) {
            return Some(i);
        } else if ends_procedure(&statements[i]) {
            return None;
        }
    }
    None
}

fn procedure_end(index: usize, statements: &[Statement]) -> usize {
    (index + 1..statements.len())
        .find(|&i| ends_procedure(&statements[i]))
        .unwrap_or(statements.len())
}

fn innermost_loop(index: usize, statements: &[Statement]) -> Option<usize> {
    let mut depth = 0;
    for i in (0..index).rev() {
        let s = &statements[i];
        if starts_procedure(s) || ends_procedure(s) {
            break;
        }
        if ends_loop(s) {
            depth += 1;
        } else if starts_loop(s) {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

/// The components of `WITH KEY` of a `READ TABLE … BINARY SEARCH`.
fn read_key(node: &SyntaxNode) -> Option<Vec<String>> {
    let w = keywords(node);
    if !w.iter().any(|x| x == "BINARY") || w.iter().any(|x| x == "USING" || x == "COMPONENTS") {
        return None;
    }
    let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    let start = parts.windows(2).position(|p| {
        p[0].as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("WITH"))
            && p[1].as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("KEY"))
    })? + 2;
    let mut fields = Vec::new();
    let mut i = start;
    while i + 2 < parts.len() {
        let (name, op) = (&parts[i], &parts[i + 1]);
        if !op.as_token().is_some_and(|t| t.text() == "=") {
            break;
        }
        match name.as_node() {
            Some(n) if n.kind() == K::PathExpr => fields.push(compact(n)),
            _ => return None,
        }
        i += 3;
    }
    (!fields.is_empty()).then_some(fields)
}

/// The fields after `COMPARING` of a `DELETE ADJACENT DUPLICATES`.
fn comparing(node: &SyntaxNode) -> Option<Vec<String>> {
    let w = keywords(node);
    let has = |x: &str| w.iter().any(|y| y == x);
    if !has("ADJACENT") || has("USING") || has("ALL") || !has("COMPARING") {
        return None;
    }
    let mut after = false;
    let mut fields = Vec::new();
    for e in node.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
        match e {
            NodeOrToken::Token(t) if t.text().eq_ignore_ascii_case("COMPARING") => after = true,
            NodeOrToken::Node(n) if after => {
                if n.kind() != K::PathExpr || n.descendants().any(|d| matches!(d.kind(), K::OffsetLength | K::Dynamic)) {
                    return None;
                }
                fields.push(compact(&n));
            }
            NodeOrToken::Node(n) if matches!(n.kind(), K::Dynamic) => return None,
            _ => {}
        }
    }
    Some(fields)
}

fn primary_key(t: &TableType) -> Option<Vec<String>> {
    if t.row.is_void() || t.row.is_unknown() || t.row.is_generic() {
        return None;
    }
    match &t.key {
        TableKey::Components { names, .. } if !names.is_empty() => Some(names.clone()),
        TableKey::Empty => Some(Vec::new()),
        TableKey::TableLine { .. } => Some(vec!["TABLE_LINE".to_string()]),
        _ => (!matches!(t.row, Type::Structure(_) | Type::Table(_))).then(|| vec!["TABLE_LINE".to_string()]),
    }
}

fn sort_fields(node: &SyntaxNode, t: &TableType) -> Option<Vec<SortField>> {
    if keywords(node).iter().any(|w| w == "STABLE") || node.descendants().any(|d| d.kind() == K::Dynamic) {
        return None;
    }
    let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    let by = parts.iter().position(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("BY")));
    let descending = parts[..by.unwrap_or(parts.len())]
        .iter()
        .any(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("DESCENDING")));
    let Some(by) = by else {
        return primary_key(t).map(|k| k.into_iter().map(|name| SortField { name, descending }).collect());
    };
    let mut out: Vec<SortField> = Vec::new();
    for e in &parts[by + 1..] {
        match e {
            NodeOrToken::Node(n) if n.kind() == K::PathExpr => {
                let name = compact(n);
                if name.starts_with('<') {
                    return None;
                }
                out.push(SortField { name, descending });
            }
            NodeOrToken::Token(t) if t.text().eq_ignore_ascii_case("DESCENDING") => {
                if let Some(l) = out.last_mut() {
                    l.descending = true;
                }
            }
            NodeOrToken::Token(t) if t.text().eq_ignore_ascii_case("ASCENDING") => {
                if let Some(l) = out.last_mut() {
                    l.descending = false;
                }
            }
            _ => {}
        }
    }
    Some(out)
}

fn matches_fields(sort: &[SortField], fields: &[String], binary: bool) -> bool {
    if sort.len() < fields.len() {
        return false;
    }
    let first = &sort[..fields.len()];
    if binary {
        return first.iter().zip(fields).all(|(s, f)| &s.name == f && !s.descending);
    }
    fields.iter().all(|f| first.iter().any(|s| &s.name == f))
}

fn target_name(n: &SyntaxNode) -> String {
    if n.kind() == K::InlineDecl {
        return n
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == K::Ident)
            .map(|t| t.text().to_ascii_uppercase())
            .unwrap_or_default();
    }
    compact(n)
}

fn sql_into_table(node: &SyntaxNode) -> Option<SyntaxNode> {
    let into = node.descendants().find(|d| d.kind() == K::SqlInto)?;
    if !keywords(&into).iter().any(|w| w == "TABLE") {
        return None;
    }
    into.children().find(|c| matches!(c.kind(), K::PathExpr | K::InlineDecl))
}

fn targets(s: &Statement) -> Vec<SyntaxNode> {
    let mut out = write_targets(s);
    out.extend(statement_targets(s.syntax()));
    if s.kind() == K::PerformStmt {
        let mut after = false;
        for e in s.syntax().children_with_tokens().filter(|e| !e.kind().is_trivia()) {
            match e {
                NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    after = matches!(t.text().to_ascii_uppercase().as_str(), "CHANGING" | "TABLES")
                        || (after && !t.text().eq_ignore_ascii_case("USING"));
                }
                NodeOrToken::Node(n) if after && n.kind() == K::PathExpr => out.push(n),
                _ => {}
            }
        }
    }
    if s.kind() == K::SelectStmt {
        out.extend(s.syntax().descendants().filter(|d| d.kind() == K::SqlInto).flat_map(|i| {
            i.children().filter(|c| matches!(c.kind(), K::PathExpr | K::InlineDecl)).collect::<Vec<_>>()
        }));
    }
    out
}

fn writes(s: &Statement, name: &str) -> bool {
    s.kind() != K::DataStmt && targets(s).iter().any(|t| target_name(t) == name)
}

fn selects_unordered(s: &Statement) -> bool {
    s.kind() == K::SelectStmt && !s.syntax().descendants().any(|d| d.kind() == K::SqlOrderBy)
}

fn fill_kind(index: usize, statements: &[Statement], name: &str) -> Fill {
    let s = &statements[index];
    match s.kind() {
        K::ClearStmt | K::RefreshStmt | K::FreeStmt | K::DeleteInternalStmt | K::ModifyInternalStmt | K::SortStmt => Fill::None,
        K::AppendStmt | K::InsertInternalStmt | K::CollectStmt => {
            if keywords(s.syntax()).iter().any(|w| w == "LINES" || w == "SORTED") {
                return Fill::Unknown;
            }
            match innermost_loop(index, statements) {
                Some(l) if selects_unordered(&statements[l]) => Fill::Unordered,
                _ => Fill::None,
            }
        }
        K::SelectStmt => {
            if sql_into_table(s.syntax()).is_some_and(|t| target_name(&t) == name) && selects_unordered(s) {
                Fill::Unordered
            } else {
                Fill::Unknown
            }
        }
        _ => Fill::Unknown,
    }
}

fn filled(name: &str, statements: &[Statement], from: usize, to: usize, kind: Fill) -> bool {
    (from + 1..to).any(|i| writes(&statements[i], name) && fill_kind(i, statements, name) == kind)
}

fn is_sort_of(s: &Statement, name: &str) -> bool {
    s.kind() == K::SortStmt
        && s.syntax().children().find(|c| c.kind() == K::PathExpr).is_some_and(|t| compact(&t) == name)
}

fn sorted_later_in_loop(name: &str, statements: &[Statement], index: usize) -> bool {
    let mut outer = innermost_loop(index, statements);
    let mut next = outer;
    while let Some(n) = next {
        outer = Some(n);
        next = innermost_loop(n, statements);
    }
    let Some(outer) = outer else { return false };
    let mut depth = 0;
    for (i, s) in statements.iter().enumerate().skip(outer + 1) {
        if starts_loop(s) {
            depth += 1;
        } else if ends_loop(s) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
        } else if i > index && is_sort_of(s, name) {
            return true;
        }
    }
    false
}

impl Rule for SortRequired {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let statements: Vec<Statement> = file.statements().collect();
        if !statements
            .iter()
            .any(|s| matches!(s.kind(), K::ReadTableStmt | K::DeleteInternalStmt))
        {
            return;
        }
        let (binary_search, adjacent) = (self.binary_search, self.adjacent_duplicates);
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for (i, statement) in statements.iter().enumerate() {
                let node = statement.syntax();
                let (table, fields, binary) = match node.kind() {
                    K::ReadTableStmt if binary_search => (node.children().next(), read_key(node), true),
                    K::DeleteInternalStmt if adjacent => {
                        (node.children().find(|c| c.kind() == K::PathExpr), comparing(node), false)
                    }
                    _ => continue,
                };
                let (Some(table), Some(fields)) = (table, fields) else { continue };
                let text = compact(&table);
                if table.kind() != K::PathExpr
                    || text.is_empty()
                    || !text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '/')
                {
                    continue;
                }
                let Some(start) = procedure_start(i, &statements) else { continue };
                let end = procedure_end(i, &statements);
                // a DATA statement or inline declaration in the procedure, before the statement
                let place = place_of(node);
                let Some(decl) = ft.local_decl(&text, &place) else { continue };
                if !matches!(decl.kind, DeclKind::Data | DeclKind::Inline) {
                    continue;
                }
                let Some(declaration) = (start + 1..i).find(|&j| {
                    let s = statement_span(&statements[j]);
                    s.start <= decl.span.start && decl.span.end <= s.end
                }) else {
                    continue;
                };
                let decl_stmt = &statements[declaration];
                let t = match ft.decl_type(decl) {
                    Type::Table(t) => t,
                    // the result of an inline SELECT is a standard table
                    _ if decl.kind == DeclKind::Inline && decl_stmt.kind() == K::SelectStmt => {
                        match Type::standard_table(Type::void("SELECT")) {
                            Type::Table(t) => t,
                            _ => continue,
                        }
                    }
                    _ => continue,
                };
                let standard = t.kind == TableKind::Standard;
                if !standard || !(decl_stmt.kind() == K::DataStmt || decl.kind == DeclKind::Inline) {
                    continue;
                }
                let verb = if binary {
                    "READ TABLE ... BINARY SEARCH"
                } else {
                    "DELETE ADJACENT DUPLICATES ... COMPARING"
                };
                let shown = table.text().to_string().trim().to_string();
                let wanted = fields.join(" ").to_lowercase();
                let previous = (start + 1..i).rev().find(|&j| is_sort_of(&statements[j], &text));
                let message = match previous {
                    Some(j) => match sort_fields(statements[j].syntax(), &t) {
                        Some(sort)
                            if !matches_fields(&sort, &fields, binary)
                                && !filled(&text, &statements, j, i, Fill::Unknown) =>
                        {
                            let by: Vec<String> = sort
                                .iter()
                                .map(|f| {
                                    format!("{}{}", f.name.to_lowercase(), if f.descending { " DESCENDING" } else { "" })
                                })
                                .collect();
                            Some(format!(
                                "{verb} on {shown} needs it sorted by {wanted}, the SORT before is by {}",
                                by.join(" ")
                            ))
                        }
                        _ => None,
                    },
                    None if !sorted_later_in_loop(&text, &statements, i)
                        && !filled(&text, &statements, start, end, Fill::Unknown)
                        && filled(&text, &statements, start, end, Fill::Unordered) =>
                    {
                        Some(format!("{verb} on {shown} needs it sorted by {wanted}, there is no SORT before"))
                    }
                    None => None,
                };
                if let Some(m) = message {
                    out.push((statement_span(statement), m));
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(SortRequired);
