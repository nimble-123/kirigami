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

/// The operands of a statement in order: its direct child nodes and the
/// direct tokens that are no keywords, operators, punctuation, trivia or
/// pragmas (`[1, a]` for `ADD 1 TO a.`).
pub fn operands(stmt: &Statement) -> Vec<kirigami_parser::abap::SyntaxElement> {
    stmt.syntax()
        .children_with_tokens()
        .filter(|e| match e {
            rowan::NodeOrToken::Node(_) => true,
            rowan::NodeOrToken::Token(t) => {
                let k = t.kind();
                !k.is_trivia()
                    && !matches!(
                        k,
                        K::Keyword
                            | K::Operator
                            | K::Period
                            | K::Comma
                            | K::Colon
                            | K::Pragma
                            | K::Opaque
                    )
            }
        })
        .collect()
}

/// The text of a node or token without surrounding trivia.
pub fn element_text<'t>(text: &'t str, e: &kirigami_parser::abap::SyntaxElement) -> &'t str {
    let span = match e {
        rowan::NodeOrToken::Node(n) => node_span(n),
        rowan::NodeOrToken::Token(t) => token_span(t),
    };
    span.text(text)
}

/// An edit that deletes a statement; with its line if nothing else is on
/// it.
pub fn delete_statement(text: &str, span: Span) -> crate::TextEdit {
    let (start, end) = (span.start as usize, span.end as usize);
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let before_blank = text[line_start..start].trim().is_empty();
    let after_blank = text[end..line_end].trim().is_empty();
    if before_blank && after_blank {
        let through = (line_end + 1).min(text.len());
        crate::TextEdit::delete(Span::new(line_start as u32, through as u32))
    } else {
        crate::TextEdit::delete(span)
    }
}

/// Reports the first syntax error of a CDS source as one finding on its
/// first line, as abaplint does: `"<label> parser error: <message> (line l,
/// column c)"`; also unreadable files of the accepted dialects.
pub fn report_cds_parse_error(
    cx: &mut crate::Context<'_>,
    label: &str,
    accept: fn(abap_syntax::cds::Dialect) -> bool,
) {
    use crate::Source;
    use kirigami_semantic::Language;
    let first_line = Span::new(0, cx.file.lines.line_range(0).end as u32);
    match cx.file.source {
        Source::Cds(parse, dialect) if accept(dialect) => {
            if let Some(e) = parse.errors().first() {
                let at = cx.file.lines.position(e.span.start);
                let message = format!(
                    "{label} parser error: {} (line {}, column {})",
                    e.message, at.line, at.column
                );
                cx.report(first_line, message);
            }
        }
        Source::Unreadable(e) => {
            let ours = cx
                .file
                .name
                .is_some_and(|n| matches!(n.language, Language::Cds(d) if accept(d)));
            if ours {
                cx.report(Span::empty(0), format!("Cannot read the file: {e}"));
            }
        }
        _ => {}
    }
}
