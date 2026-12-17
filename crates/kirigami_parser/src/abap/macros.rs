//! Macro expansion, as abaplint does it.
//!
//! abaplint replaces every call of a macro defined with `DEFINE …
//! END-OF-DEFINITION` by the statements of its body, with the placeholders
//! `&1` … `&9` replaced by the arguments of the call, and checks these
//! statements like any other. [`expand`] builds the same statements as
//! text: a copy of the source with the expansion of each call inserted after
//! it, one statement per line. Parsing that copy gives a tree in which the
//! expanded statements stand in their blocks (a method counts them, flow
//! analysis sees them); [`Expansion`] maps positions in it back to the
//! source, where everything in an expansion belongs to its call.
//!
//! Like abaplint, the expansion is built from the tokens of the body:
//! comments and pragmas are dropped, a chained statement becomes one
//! statement per part, and the tokens of a statement are separated by one
//! space unless they touch in the body. Calls inside an expansion are
//! expanded as well, except for a macro that is already being expanded.
//! Only macros of the same source are known.

use super::{Parse, SyntaxKind, SyntaxNode, significant, split};
use abap_syntax::abap::{self as lexer, TokenKind as L};
use abap_syntax::{SourceText, Span};
use std::collections::HashMap;

/// A source with its macro calls expanded; see the module documentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    text: String,
    /// Sorted by position, not overlapping.
    regions: Vec<Region>,
}

/// The expansion of one macro call in [`Expansion::text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// Where the expansion is, in the expanded text.
    pub span: Span,
    /// The call in the source: from the macro name (for a part of a chained
    /// call, from the name in the head) to its last argument.
    pub call: Span,
}

/// Where a position of the expanded text comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The source itself, at this offset.
    Source(u32),
    /// The expansion of the macro call with this span in the source.
    Macro(Span),
}

impl Expansion {
    /// The source with the expansions inserted.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The expansions, by position.
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// Where an offset of the expanded text comes from. The end of an
    /// expansion is the source position after it.
    pub fn origin(&self, offset: u32) -> Origin {
        let mut shift = 0;
        for r in &self.regions {
            if offset < r.span.start {
                break;
            }
            if offset < r.span.end {
                return Origin::Macro(r.call);
            }
            shift += r.span.len();
        }
        Origin::Source(offset - shift)
    }

    /// Maps a span of the expanded text to the source: a span that starts
    /// in an expansion becomes its call; otherwise both ends are mapped,
    /// and an end inside an expansion moves to where the expansion stands.
    pub fn map_span(&self, span: Span) -> (Span, bool) {
        match self.origin(span.start) {
            Origin::Macro(call) => (call, true),
            Origin::Source(start) => {
                let end = match self.origin(span.end) {
                    Origin::Source(end) => end,
                    Origin::Macro(_) => self.before_region(span.end),
                };
                (Span::new(start, end.max(start)), false)
            }
        }
    }

    /// Whether a span of the expanded text touches an expansion.
    pub fn touches(&self, span: Span) -> bool {
        self.regions
            .iter()
            .any(|r| span.start < r.span.end && r.span.start < span.end.max(span.start + 1))
    }

    /// The source offset where the expansion that contains `offset` is
    /// inserted.
    fn before_region(&self, offset: u32) -> u32 {
        let mut shift = 0;
        for r in &self.regions {
            if offset < r.span.end {
                return r.span.start - shift;
            }
            shift += r.span.len();
        }
        offset - shift
    }
}

/// The macros a source defines: name (lower case) and body statements, in
/// order of definition.
pub fn definitions(parse: &Parse) -> Vec<(String, Vec<String>)> {
    parse
        .syntax()
        .descendants()
        .filter(|n| n.kind() == SyntaxKind::DefineBlock)
        .filter_map(|n| definition(&n))
        .map(|(name, body)| (name, body_statements(&body)))
        .collect()
}

/// Expands the calls of the macros defined in the source; `None` if there
/// is no call with a non-empty expansion.
pub fn expand(text: &str, parse: &Parse) -> Option<Expansion> {
    expand_with(text, parse, &HashMap::new())
}

/// Expands the calls of the macros defined in the source and of `external`
/// ones (defined in an include, name in lower case); those of the source
/// come first.
pub fn expand_with(
    text: &str,
    parse: &Parse,
    external: &HashMap<String, Vec<String>>,
) -> Option<Expansion> {
    let root = parse.syntax();
    let mut macros: HashMap<String, Vec<String>> = HashMap::new();
    let mut calls: Vec<(u32, Span, String)> = Vec::new();
    for node in root.descendants() {
        match node.kind() {
            SyntaxKind::DefineBlock => {
                if let Some((name, body)) = definition(&node) {
                    // the first definition counts, as in abaplint
                    macros.entry(name).or_insert_with(|| body_statements(&body));
                }
            }
            SyntaxKind::MacroCallStmt => {
                if let Some(call) = call(text, &node) {
                    calls.push(call);
                }
            }
            _ => {}
        }
    }
    for (name, body) in external {
        macros.entry(name.clone()).or_insert_with(|| body.clone());
    }
    if calls.is_empty() || macros.is_empty() {
        return None;
    }

    let mut out = String::with_capacity(text.len() + text.len() / 4);
    let mut regions = Vec::new();
    let mut copied = 0usize;
    let mut seen = Vec::new();
    for (after, call, statement) in calls {
        let mut expanded = String::new();
        expand_statement(&statement, &macros, &mut seen, &mut expanded, 0);
        if expanded.is_empty() {
            continue;
        }
        let at = insertion_point(text, after as usize);
        out.push_str(&text[copied..at]);
        copied = at;
        // a line break added before the expansion belongs to it
        let start = out.len() as u32;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&expanded);
        regions.push(Region {
            span: Span::new(start, out.len() as u32),
            call,
        });
    }
    if regions.is_empty() {
        return None;
    }
    out.push_str(&text[copied..]);
    Some(Expansion { text: out, regions })
}

/// The name (lower case) and the body text of a `DEFINE` block.
fn definition(block: &SyntaxNode) -> Option<(String, String)> {
    let define = block
        .children()
        .find(|n| n.kind() == SyntaxKind::DefineStmt)?;
    let name = define
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == SyntaxKind::Ident)?
        .text()
        .to_ascii_lowercase();
    let body = block
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == SyntaxKind::Opaque)
        .map(|t| t.text().to_string())
        .unwrap_or_default();
    Some((name, body))
}

/// The statements of a macro body as abaplint concatenates them, each with
/// its period; a chained statement gives one statement per part.
pub fn body_statements(body: &str) -> Vec<String> {
    let src = SourceText::from_normalized(body.to_string());
    let lexed = lexer::lex(&src);
    let toks = significant(&lexed);
    let mut out = Vec::new();
    for r in split(&toks) {
        if r.end == r.start {
            continue;
        }
        let end = if r.period.is_some() { "." } else { "" };
        match r.colon {
            None => {
                let spans: Vec<Span> = toks[r.start..r.end].iter().map(|t| t.span).collect();
                out.push(concat(body, &spans) + end);
            }
            Some(colon) => {
                let head: Vec<Span> = toks[r.start..colon].iter().map(|t| t.span).collect();
                let mut bounds = vec![colon];
                bounds.extend(&r.commas);
                bounds.push(r.end);
                for (n, w) in bounds.windows(2).enumerate() {
                    let mut spans = head.clone();
                    spans.extend(toks[w[0] + 1..w[1]].iter().map(|t| t.span));
                    if spans.is_empty() {
                        continue;
                    }
                    // every part ends with a period, the last one only if the
                    // chain has one
                    let last = n + 2 == bounds.len();
                    out.push(concat(body, &spans) + if last { end } else { "." });
                }
            }
        }
    }
    out
}

/// Joins tokens: without a space where they touch, otherwise with one.
fn concat(text: &str, spans: &[Span]) -> String {
    let mut out = String::new();
    let mut prev: Option<Span> = None;
    for s in spans {
        if prev.is_some_and(|p| p.end != s.start) {
            out.push(' ');
        }
        out.push_str(s.text(text));
        prev = Some(*s);
    }
    out
}

/// A macro call in the source: where its statement (or chain) ends, its
/// span, and the call as one statement (the head of a chain included).
fn call(text: &str, stmt: &SyntaxNode) -> Option<(u32, Span, String)> {
    let mut spans = Vec::new();
    let parent = stmt.parent();
    let chain = parent
        .as_ref()
        .filter(|p| p.kind() == SyntaxKind::ChainStmt);
    if let Some(chain) = chain
        && let Some(head) = chain.children().find(|n| n.kind() == SyntaxKind::ChainHead)
    {
        spans.extend(tokens(&head));
    }
    spans.extend(tokens(stmt));
    let first = spans.first()?;
    let last = spans.last()?;
    let call = Span::new(first.start, last.end);
    let end = chain.unwrap_or(stmt).text_range().end().into();
    Some((end, call, concat(text, &spans) + "."))
}

/// The spans of the significant tokens of a node, without punctuation and
/// pragmas.
fn tokens(node: &SyntaxNode) -> Vec<Span> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| {
            let k = t.kind();
            !k.is_trivia()
                && !matches!(
                    k,
                    SyntaxKind::Pragma | SyntaxKind::Period | SyntaxKind::Comma | SyntaxKind::Colon
                )
        })
        .map(|t| crate::span_of(t.text_range()))
        .collect()
}

/// Where the expansion of a statement that ends at `after` goes: at the
/// start of the next line if only whitespace or a comment follows on the
/// line, otherwise right after the statement.
fn insertion_point(text: &str, after: usize) -> usize {
    let rest = &text[after..];
    let line = rest.find('\n').map_or(rest, |i| &rest[..i]);
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('"') {
        (after + line.len() + 1).min(text.len())
    } else {
        after
    }
}

/// Appends the expansion of a statement, if it calls a macro that is not
/// being expanded already: the statements of the body with the arguments in
/// place, each on a line of its own and followed by its own expansion.
fn expand_statement(
    statement: &str,
    macros: &HashMap<String, Vec<String>>,
    seen: &mut Vec<String>,
    out: &mut String,
    depth: usize,
) {
    // a recursion guard beyond the one for the macro itself: each level adds
    // a macro to `seen`, so this only bounds memory for absurd input
    if depth > 64 {
        return;
    }
    let src = SourceText::from_normalized(statement.to_string());
    let lexed = lexer::lex(&src);
    let toks = significant(&lexed);
    let Some(first) = toks.first().filter(|t| t.kind == L::Word) else {
        return;
    };
    let name = first.span.text(statement).to_ascii_lowercase();
    let Some(body) = macros.get(&name) else {
        return;
    };
    if seen.contains(&name) {
        return;
    }
    let args = arguments(statement, &toks);
    seen.push(name);
    for s in body {
        let mut s = s.clone();
        for (i, arg) in args.iter().enumerate() {
            s = s.replace(&format!("&{}", i + 1), arg);
        }
        out.push_str(&s);
        out.push('\n');
        expand_statement(&s, macros, seen, out, depth + 1);
    }
    seen.pop();
}

/// The arguments of a call: the tokens after the name up to the closing
/// period, where tokens that touch make one argument.
fn arguments(text: &str, toks: &[super::matcher::Tok]) -> Vec<String> {
    let mut end = toks.len();
    if end > 1 && matches!(toks[end - 1].kind, L::Period | L::Comma) {
        end -= 1;
    }
    let mut out: Vec<String> = Vec::new();
    let mut prev: Option<Span> = None;
    for t in toks.iter().take(end).skip(1) {
        match (prev, out.last_mut()) {
            (Some(p), Some(last)) if p.end == t.span.start => last.push_str(t.span.text(text)),
            _ => out.push(t.span.text(text).to_string()),
        }
        prev = Some(t.span);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(src: &str) -> Option<String> {
        let text = SourceText::from_normalized(src.to_string());
        let parse = super::super::parse(&text);
        expand(src, &parse).map(|e| e.text().to_string())
    }

    #[test]
    fn replaces_placeholders_and_splits_chains() {
        let src = "DEFINE m.\n  WRITE &1. \" c\n  DATA: a TYPE &2, b TYPE i.\nEND-OF-DEFINITION.\nm x string.\n";
        assert_eq!(
            expanded(src).unwrap(),
            format!("{src}WRITE x.\nDATA a TYPE string.\nDATA b TYPE i.\n")
        );
    }

    #[test]
    fn expands_chained_calls_after_the_chain() {
        let src = "DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\nm: y, z. \" hi\nWRITE 1.\n";
        assert_eq!(
            expanded(src).unwrap(),
            "DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\nm: y, z. \" hi\nWRITE y.\nWRITE z.\nWRITE 1.\n"
        );
    }

    #[test]
    fn glued_tokens_make_one_argument() {
        let src = "DEFINE m.\n  x = &1.\nEND-OF-DEFINITION.\nm lo->get( 1 ). WRITE 1.";
        assert_eq!(
            expanded(src).unwrap(),
            "DEFINE m.\n  x = &1.\nEND-OF-DEFINITION.\nm lo->get( 1 ).\nx = lo->get(.\n WRITE 1."
        );
    }

    #[test]
    fn nested_calls_expand_but_recursion_stops() {
        let src = "DEFINE a.\n  b &1.\n  a.\nEND-OF-DEFINITION.\nDEFINE b.\n  WRITE &1.\nEND-OF-DEFINITION.\na 1.\n";
        let out = expanded(src).unwrap();
        assert!(out.ends_with("a 1.\nb 1.\nWRITE 1.\na.\n"), "{out}");
    }

    #[test]
    fn no_calls_no_expansion() {
        assert_eq!(
            expanded("DEFINE m.\n  WRITE 1.\nEND-OF-DEFINITION.\n"),
            None
        );
        assert_eq!(expanded("WRITE 1.\n"), None);
    }

    #[test]
    fn maps_positions_back() {
        let src = "DEFINE m.\n  WRITE 1.\nEND-OF-DEFINITION.\nm.\nWRITE 2.\n";
        let text = SourceText::from_normalized(src.to_string());
        let e = expand(src, &super::super::parse(&text)).unwrap();
        let call = src.find("m.\nWRITE 2").unwrap() as u32;
        let inside = e.text().find("WRITE 1.\nWRITE 2").unwrap() as u32;
        assert_eq!(e.origin(inside), Origin::Macro(Span::new(call, call + 1)));
        let after = e.text().rfind("WRITE 2").unwrap() as u32;
        assert_eq!(
            e.origin(after),
            Origin::Source(src.rfind("WRITE 2").unwrap() as u32)
        );
    }
}
