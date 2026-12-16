//! `prefer_inline_cast`: a `CAST` helper read only once, right in the next
//! statement.

use crate::flow::{Kind, Procedure, object_supported};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_inline_cast",
    title: "Prefer Inline CAST",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `DATA(t) = CAST type( source ).` when the object reference `t` is read \
                  exactly once and otherwise not used, and that read is in the immediately following \
                  statement: the source of a plain assignment `x = t.` or `x = t->attr.`, the \
                  receiver of a single method call `t->m( )`, or a named argument `p = t` of a \
                  functional call of a known method whose other arguments are variables or literals \
                  (then the `CAST` operand must be a plain field chain). Not reported: `CAST #`, \
                  `LET`, `->*`, field symbols, pragmas, chained statements, explicit `EXPORTING`, \
                  comments between the two statements, objects with syntax errors, macros or dynamic \
                  parts. The fix writes the `CAST` at the read and removes the helper.",
    bad_example: "DATA(helper) = CAST lcl_node( object ).\nresult = helper->get_tokens( ).",
    good_example: "result = CAST lcl_node( object )->get_tokens( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferInlineCast {}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !e.kind().is_trivia() && e.kind() != K::Period)
        .collect()
}

fn plain_statement(node: &SyntaxNode) -> bool {
    let Some(stmt) = Statement::cast(node.clone()) else { return false };
    stmt.chain().is_none()
        && stmt.pragmas().is_empty()
        && !node
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| t.kind() == K::Pragma)
}

/// `target = source.` with `=`: the target and source nodes.
fn assignment(node: &SyntaxNode) -> Option<(SyntaxNode, SyntaxNode)> {
    if node.kind() != K::AssignmentStmt {
        return None;
    }
    match significant(node).as_slice() {
        [NodeOrToken::Node(target), NodeOrToken::Token(op), NodeOrToken::Node(source)] if op.text() == "=" => {
            Some((target.clone(), source.clone()))
        }
        _ => None,
    }
}

/// A field symbol read anywhere in the statement (not the target).
fn reads_field_symbol(node: &SyntaxNode, target: Option<&SyntaxNode>) -> bool {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Ident && t.text().starts_with('<'))
        .any(|t| !target.is_some_and(|g| g.text_range().contains_range(t.text_range())))
}

/// The `CAST` of `DATA(t) = CAST type( source ).` and the name token `t`.
fn cast_declaration(node: &SyntaxNode) -> Option<(SyntaxNode, SyntaxToken)> {
    if !plain_statement(node) {
        return None;
    }
    let (target, source) = assignment(node)?;
    if target.kind() != K::InlineDecl
        || !target
            .first_token()
            .is_some_and(|t| t.text().eq_ignore_ascii_case("DATA"))
        || source.kind() != K::ConstructorExpr
        || !source
            .first_token()
            .is_some_and(|t| t.text().eq_ignore_ascii_case("CAST"))
        || reads_field_symbol(node, None)
    {
        return None;
    }
    let type_name = source.children().find(|n| n.kind() == K::TypeName)?;
    if type_name.text().to_string().trim() == "#"
        || source
            .children_with_tokens()
            .any(|e| e.kind() == K::Keyword && e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("LET")))
    {
        return None;
    }
    let name = target
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| t.kind() == K::Ident)?;
    Some((source, name))
}

/// A target of one token or an inline declaration.
fn simple_target(target: &SyntaxNode) -> bool {
    match target.kind() {
        K::InlineDecl => true,
        K::PathExpr => {
            matches!(significant(target).as_slice(), [NodeOrToken::Token(t)] if t.kind() == K::Ident && !t.text().starts_with('<'))
        }
        _ => false,
    }
}

/// A literal or a variable of one token.
fn plain_source(source: &SyntaxNode) -> bool {
    match source.kind() {
        K::Literal => true,
        K::PathExpr => matches!(significant(source).as_slice(), [NodeOrToken::Token(t)] if t.kind() == K::Ident),
        _ => false,
    }
}

/// The `CAST` operand is a field chain without calls, table expressions and
/// offsets or lengths.
fn plain_cast_operand(cast: &SyntaxNode) -> bool {
    let inner: Vec<_> = cast.children().filter(|n| n.kind() != K::TypeName).collect();
    let [operand] = inner.as_slice() else { return false };
    operand.kind() == K::PathExpr
        && !operand
            .descendants()
            .any(|n| matches!(n.kind(), K::ArgList | K::TableExpr | K::OffsetLength))
}

fn supported_use(ft: &FileTyper<'_, '_>, statement: &SyntaxNode, read: &SyntaxToken, cast: &SyntaxNode) -> bool {
    if !plain_statement(statement) || statement.descendants().any(|n| n.kind() == K::ParamGroup) {
        return false;
    }
    let chain = match statement.kind() {
        K::AssignmentStmt => {
            let Some((target, source)) = assignment(statement) else { return false };
            if !simple_target(&target) || reads_field_symbol(statement, Some(&target)) || source.kind() != K::PathExpr {
                return false;
            }
            let parts = significant(&source);
            if !parts.iter().any(|e| e.kind() == K::ArgList) {
                return match parts.as_slice() {
                    [NodeOrToken::Token(t)] => t == read,
                    [NodeOrToken::Token(t), NodeOrToken::Token(sep), NodeOrToken::Token(attr)] => {
                        t == read && sep.text() == "->" && attr.kind() == K::Ident
                    }
                    _ => false,
                };
            }
            source
        }
        K::CallStmt => {
            if reads_field_symbol(statement, None) {
                return false;
            }
            match significant(statement).as_slice() {
                [NodeOrToken::Node(n)] if n.kind() == K::PathExpr => n.clone(),
                _ => return false,
            }
        }
        _ => return false,
    };
    let parts = significant(&chain);
    let (receiver, args) = match parts.as_slice() {
        [NodeOrToken::Token(m), NodeOrToken::Node(args)] if m.kind() == K::Ident && args.kind() == K::ArgList => {
            (None, args.clone())
        }
        [NodeOrToken::Token(r), NodeOrToken::Token(sep), NodeOrToken::Token(m), NodeOrToken::Node(args)]
            if m.kind() == K::Ident && args.kind() == K::ArgList && matches!(sep.text(), "->" | "=>") =>
        {
            (Some((r.clone(), sep.text() == "->")), args.clone())
        }
        _ => return false,
    };
    if let Some((r, true)) = &receiver
        && r == read
    {
        // The receiver is evaluated first.
        return true;
    }
    if statement.kind() != K::AssignmentStmt || !plain_cast_operand(cast) {
        return false;
    }
    let known = crate::calls::called_method(ft, &chain, &args)
        .is_some_and(|(class, method)| ft.typer.method_parameters(&class, &method).is_some());
    if !known {
        return false;
    }
    let named: Vec<SyntaxNode> = args.children().collect();
    if named.is_empty() || named.iter().any(|n| n.kind() != K::NamedArg) {
        return false;
    }
    let values: Vec<SyntaxNode> = named.iter().filter_map(|n| n.children().last()).collect();
    values.len() == named.len()
        && values.iter().any(|v| v.first_token().is_some_and(|t| t == *read))
        && values.iter().all(plain_source)
}

/// No comment or other statement between the two statements.
fn adjacent(first: &SyntaxNode, second: &SyntaxNode) -> bool {
    let mut e = first.next_sibling_or_token();
    while let Some(el) = e {
        match &el {
            NodeOrToken::Node(n) if n == second => return true,
            NodeOrToken::Token(t) if t.kind().is_trivia() && !t.kind().is_comment() => {}
            _ => return false,
        }
        e = el.next_sibling_or_token();
    }
    // The next statement starts after leading trivia of its own.
    false
}

fn leading_comment(node: &SyntaxNode) -> bool {
    node.children_with_tokens()
        .take_while(|e| e.kind().is_trivia())
        .any(|e| e.kind().is_comment())
}

/// Identifier tokens of a name that are no component.
fn name_tokens(root: &SyntaxNode, name: &str) -> Vec<SyntaxToken> {
    let mut out = Vec::new();
    let mut prev: Option<SyntaxToken> = None;
    for t in root
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
    {
        let component = prev.as_ref().is_some_and(|p| {
            matches!(p.text(), "-" | "->" | "=>" | "~") && p.text_range().end() == t.text_range().start()
        });
        if !component && matches!(t.kind(), K::Ident | K::Keyword) && t.text().eq_ignore_ascii_case(name) {
            out.push(t.clone());
        }
        prev = Some(t);
    }
    out
}

fn candidate(
    ft: &FileTyper<'_, '_>,
    text: &str,
    decl: &SyntaxNode,
    next: &SyntaxNode,
    read: &SyntaxToken,
) -> Option<(Span, Fix)> {
    let (cast, name) = cast_declaration(decl)?;
    if !adjacent(decl, next) || leading_comment(next) {
        return None;
    }
    if !matches!(ft.variable(name.text(), decl), Type::ObjectRef(_)) || !supported_use(ft, next, read, &cast) {
        return None;
    }
    let edits = vec![
        TextEdit::replace(token_span(read), cast.text().to_string().trim().to_string()),
        delete_statement(text, node_span(decl)),
    ];
    Some((
        token_span(&name),
        Fix {
            title: "Inline the CAST".to_string(),
            edits,
            safe: false,
        },
    ))
}

impl Rule for PreferInlineCast {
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
        let root = file.syntax();
        if root.descendants().any(|n| matches!(n.kind(), K::Dynamic | K::Error))
            || !root
                .descendants()
                .any(|n| n.kind() == K::ConstructorExpr && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("CAST")))
        {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, Fix)> = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                for v in p.locals.iter().filter(|v| v.inline) {
                    let decl = &p.statements[v.declaration].node;
                    let Some(next) = p.statements.get(v.declaration + 1) else { continue };
                    let [read] = v.occurrences.as_slice() else { continue };
                    if read.kind != Kind::Read || read.statement != v.declaration + 1 {
                        continue;
                    }
                    if let Some(f) = candidate(ft, text, decl, &next.node, &read.token) {
                        found.push(f);
                    }
                }
            }
            // Program-level code: the helper is read nowhere else in the file.
            for decl in root.descendants().filter(|n| n.kind() == K::AssignmentStmt) {
                if decl.ancestors().any(|a| matches!(a.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock | K::ModuleBlock)) {
                    continue;
                }
                let Some((_, name)) = cast_declaration(&decl) else { continue };
                let uses: Vec<SyntaxToken> = name_tokens(&root, name.text())
                    .into_iter()
                    .filter(|t| *t != name)
                    .collect();
                let [read] = uses.as_slice() else { continue };
                let Some(next) = decl.next_sibling() else { continue };
                if !next.text_range().contains_range(read.text_range()) {
                    continue;
                }
                if let Some(f) = candidate(ft, text, &decl, &next, read) {
                    found.push(f);
                }
            }
            found
        });
        for (span, fix) in found {
            cx.report_with_fix(span, "Inline single-use CAST helper", fix);
        }
    }
}

declare_rule!(PreferInlineCast);
