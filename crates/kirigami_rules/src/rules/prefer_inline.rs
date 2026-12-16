//! `prefer_inline`: local variables whose first use writes them, which an
//! inline declaration can declare.

use crate::rules::unused_variables::statement_at;
use crate::unused::View;
use crate::util::{concat_tokens, delete_part, with_file_typer, write_targets};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::symbols::{Decl, DeclKind, Owner};
use kirigami_semantic::types::Type;
use rowan::{TextRange, TextSize};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_inline",
    title: "Prefer Inline Declarations",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports local variables and field symbols of methods and forms whose first use \
                  writes the whole variable in an assignment (not `?=`, no `#(`), `CATCH … INTO`, \
                  `READ TABLE` or `LOOP AT`. Not reported: generic or void types, variables used in \
                  a type (`LIKE`), structures declared with `BEGIN OF`, a literal or string template \
                  of another type than the variable, statements that read data of a generic or \
                  void type, objects with syntax errors. The fix removes the declaration and \
                  declares the variable inline.",
    bad_example: "DATA foo TYPE i.\nfoo = 2.",
    good_example: "DATA(foo) = 2.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferInline {}

/// How a reference uses a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Read,
    Write,
    /// In a type: `LIKE x`.
    Type,
}

/// The token at a span.
pub(crate) fn token_at(file: &SourceFile, span: Span) -> Option<SyntaxToken> {
    let range = TextRange::new(TextSize::from(span.start), TextSize::from(span.end));
    match file.syntax().covering_element(range) {
        NodeOrToken::Token(t) => Some(t),
        NodeOrToken::Node(n) => n
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.text_range() == range),
    }
}

fn first_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| !t.kind().is_trivia() && t.kind() != K::At)
}

/// Whether the reference writes the variable, as abaplint's write
/// references: the first token of a target.
pub(crate) fn use_of(token: &SyntaxToken, stmt: &Statement) -> Use {
    if token.parent_ancestors().any(|a| a.kind() == K::TypeSpec) {
        return Use::Type;
    }
    let is_first = |n: &SyntaxNode| first_token(n).is_some_and(|t| t == *token);
    if write_targets(stmt).iter().any(is_first) {
        return Use::Write;
    }
    let node = stmt.syntax();
    // `ASSIGNING <fs>`, `REFERENCE INTO r` of LOOP and READ TABLE; `INTO @x`
    if matches!(node.kind(), K::LoopStmt | K::ReadTableStmt) {
        let mut after = false;
        for e in node.children_with_tokens() {
            match e {
                NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    after = matches!(t.text().to_ascii_uppercase().as_str(), "ASSIGNING" | "INTO");
                }
                NodeOrToken::Token(t) if t.kind().is_trivia() => {}
                NodeOrToken::Token(_) => after = false,
                NodeOrToken::Node(n) => {
                    if after && is_first(&n) {
                        return Use::Write;
                    }
                    after = false;
                }
            }
        }
    }
    if let Some(into) = token.parent_ancestors().find(|a| a.kind() == K::SqlInto)
        && into
            .children()
            .filter(|c| c.kind() == K::PathExpr)
            .any(|c| is_first(&c))
    {
        return Use::Write;
    }
    Use::Read
}

/// The type of a literal as abaplint's: `'abc'` is `c LENGTH 3`, `` `abc` ``
/// a string, a number an integer.
pub(crate) fn literal_type(node: &SyntaxNode) -> Option<Type> {
    let t = node
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| !t.kind().is_trivia())?;
    let text = t.text();
    match t.kind() {
        K::Number => {
            let v: i64 = text.parse().ok()?;
            (v.abs() <= 2_147_483_647).then_some(Type::Integer { bytes: 4 })
        }
        K::CharLiteral => {
            let inner = text.len().saturating_sub(2) - text[1..text.len() - 1].matches("''").count();
            Some(Type::Char(inner.max(1) as u32))
        }
        K::StringLiteral => Some(Type::String),
        _ => None,
    }
}

/// Same runtime type, for elementary types.
pub(crate) fn identical_types_literal(a: &Type, b: &Type) -> bool {
    if a.is_void() || b.is_void() || a.is_unknown() || b.is_unknown() || a.is_generic() || b.is_generic() {
        return false;
    }
    match (a, b) {
        (Type::Structure(_) | Type::Table(_), _) => false,
        _ => a == b,
    }
}

/// A statement reads data of a generic or void type.
fn generic_read(ft: &FileTyper<'_, '_>, stmt: &SyntaxNode, write: &SyntaxToken) -> bool {
    for path in stmt.descendants().filter(|n| n.kind() == K::PathExpr) {
        let Some(first) = path
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| !t.kind().is_trivia())
        else {
            continue;
        };
        if first == *write || first.kind() != K::Ident {
            continue;
        }
        // attributes after `->`, `=>` and `~`: the type of the whole path
        let attribute = path
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| matches!(t.text(), "->" | "=>" | "~"));
        let call = path.children().any(|c| c.kind() == K::ArgList);
        // an unknown class has no attributes abaplint resolves
        let unknown_class = first
            .next_sibling_or_token()
            .is_some_and(|e| e.as_token().is_some_and(|t| t.text() == "=>"))
            && ft.typer.class(first.text().trim_start_matches('!')).is_none();
        if attribute && !call && !unknown_class && !path.ancestors().skip(1).any(|a| a.kind() == K::PathExpr) {
            let t = ft.type_of(&path);
            if t.is_generic() || t.contains_void() {
                return true;
            }
        }
        let name = first.text().trim_start_matches('!').to_ascii_uppercase();
        if name == "SY" || name == "SYST" || name == "ME" || name == "SUPER" {
            continue;
        }
        // a method call or a class
        let next = first.next_sibling_or_token().filter(|e| !e.kind().is_trivia());
        if next
            .as_ref()
            .is_some_and(|e| e.kind() == K::ArgList || e.as_token().is_some_and(|t| t.text() == "=>"))
        {
            continue;
        }
        // in SQL: a column unless it is a host variable
        let sql = path.ancestors().any(|a| {
            matches!(
                a.kind(),
                K::SqlSelect | K::SqlFieldList | K::SqlField | K::SqlSource | K::SqlJoin | K::SqlOrderBy
            )
        });
        let host = path.ancestors().any(|a| matches!(a.kind(), K::SqlHost | K::SqlInto))
            || std::iter::successors(path.prev_sibling_or_token(), |e| e.prev_sibling_or_token())
                .find(|e| !e.kind().is_trivia())
                .is_some_and(|e| e.kind() == K::At);
        if sql && !host {
            continue;
        }
        // only names that resolve to a data object
        let place = place_of(&path);
        let t = match ft.local_decl(&name, &place) {
            Some(d) => ft.decl_type(d),
            None => match ft.typer.variable_type(&name, &place) {
                Some(t) => t,
                None => continue,
            },
        };
        if t.is_generic() || t.contains_void() {
            return true;
        }
    }
    false
}

/// Where the declaration can be replaced: the token after the write is
/// separated from it, or ends the statement.
fn pure_write(token: &SyntaxToken) -> bool {
    let mut next = token.next_token();
    while let Some(t) = &next {
        if !t.kind().is_trivia() {
            break;
        }
        next = t.next_token();
    }
    match next {
        None => false,
        Some(n) => n.text_range().start() != token.text_range().end() || n.text() == "." || n.text() == ",",
    }
}

impl Rule for PreferInline {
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
        let registry = cx.registry;
        let info = registry.info(cx.file.id);
        let candidates: Vec<&Decl> = info
            .symbols
            .decls
            .iter()
            .filter(|d| {
                d.owner == Owner::Local
                    && matches!(d.kind, DeclKind::Data | DeclKind::FieldSymbol | DeclKind::Static)
                    && d.place
                        .procedure
                        .as_deref()
                        .is_some_and(|p| !p.starts_with("FUNCTION "))
            })
            .collect();
        if candidates.is_empty() || cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        if cx.file.name.is_some_and(|n| n.object_type == "PROG")
            && !registry.include_graph().mains(cx.file.id).contains(&cx.file.id)
        {
            return;
        }
        if View::new(registry, cx.file.id).has_syntax_errors() {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, String, Fix)> = Vec::new();
            for d in candidates {
                let t = ft.decl_type(d);
                if t.is_generic() || t.contains_void() {
                    continue;
                }
                let mut first_read: Option<(SyntaxToken, Statement)> = None;
                let mut first_write: Option<(SyntaxToken, Statement)> = None;
                let mut typed = false;
                for span in &d.refs {
                    let Some(token) = token_at(file, *span) else { continue };
                    let Some(stmt) = token.parent_ancestors().find_map(Statement::cast) else {
                        continue;
                    };
                    match use_of(&token, &stmt) {
                        Use::Type => typed = true,
                        Use::Read if first_read.is_none() => first_read = Some((token, stmt)),
                        Use::Write if first_write.is_none() => first_write = Some((token, stmt)),
                        _ => {}
                    }
                }
                if typed {
                    continue;
                }
                let line = |t: &SyntaxToken| text[..usize::from(t.text_range().start())].matches('\n').count();
                let (write, stmt) = match (first_read, first_write) {
                    (None, Some(w)) => w,
                    (Some(r), Some(w)) if line(&w.0) != line(&r.0) && w.0.text_range().start() < r.0.text_range().start() => w,
                    _ => continue,
                };
                if !pure_write(&write) {
                    continue;
                }
                let node = stmt.syntax();
                if !matches!(
                    node.kind(),
                    K::AssignmentStmt | K::MoveStmt | K::CatchStmt | K::ReadTableStmt | K::LoopStmt
                ) {
                    continue;
                }
                // `x += 1` reads the target as well
                if node.kind() == K::AssignmentStmt
                    && node
                        .children_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .any(|t| t.kind() == K::Operator && t.text().len() > 1 && t.text().ends_with('=') && t.text() != "?=")
                {
                    continue;
                }
                let concat = concat_tokens(&stmt);
                if concat.contains("?=") || concat.contains(" #(") {
                    continue;
                }
                if generic_read(ft, node, &write) {
                    continue;
                }
                if node.kind() == K::AssignmentStmt
                    && let Some(source) = node.children().nth(1)
                {
                    match source.kind() {
                        K::Literal => {
                            if !literal_type(&source).is_some_and(|l| identical_types_literal(&l, &t)) {
                                continue;
                            }
                        }
                        K::TemplateExpr if t != Type::String => continue,
                        _ => {}
                    }
                }
                let Some(decl_stmt) = statement_at(file, d.span.start) else { continue };
                if concat_tokens(&decl_stmt).to_ascii_uppercase().contains("BEGIN OF") {
                    continue;
                }
                let name = &text[d.span.start as usize..d.span.end as usize];
                let replace = if name.starts_with('<') {
                    format!("FIELD-SYMBOL({name})")
                } else {
                    format!("DATA({name})")
                };
                let span = crate::util::token_span(&write);
                let fix = Fix {
                    title: "Declare inline".to_string(),
                    edits: vec![delete_part(text, &decl_stmt), TextEdit::replace(span, replace)],
                    safe: false,
                };
                found.push((d.span, format!("Prefer Inline Declarations, {}", d.name), fix));
            }
            found
        });
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(PreferInline);
