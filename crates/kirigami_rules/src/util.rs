//! Helpers shared by rules.

use abap_syntax::Span;
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;

/// The span of a node without leading and trailing trivia.
pub fn node_span(node: &SyntaxNode) -> Span {
    span_of(kirigami_parser::abap::ast::trimmed_range(node))
}

pub fn token_span(token: &SyntaxToken) -> Span {
    span_of(token.text_range())
}

/// The span of a statement as abaplint reports it: from its first token
/// (for a part of a chained statement, the first token of the shared head)
/// to its last token.
pub fn statement_span(stmt: &Statement) -> Span {
    let own = node_span(stmt.syntax());
    match stmt.head() {
        Some(head) => Span::new(node_span(&head).start.min(own.start), own.end),
        None => own,
    }
}

/// The first significant token of a statement as written out (the chain
/// head's for a chain part).
pub fn first_token(stmt: &Statement) -> Option<SyntaxToken> {
    stmt.tokens().into_iter().next()
}

/// The direct keyword tokens of a node, that is not those of nested nodes.
pub fn direct_keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// Whether the statement, written out, contains the keyword anywhere.
pub fn has_keyword(stmt: &Statement, word: &str) -> bool {
    stmt.tokens()
        .iter()
        .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// The significant tokens of a statement joined by one blank, upper case:
/// `"FREE MEMORY"`.
pub fn concat_upper(stmt: &Statement) -> String {
    let mut out = String::new();
    for t in stmt.tokens() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&t.text().to_ascii_uppercase());
    }
    out
}
