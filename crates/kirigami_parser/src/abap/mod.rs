//! The ABAP parser.
//!
//! [`parse`] works in three steps on the token stream of the lexer:
//!
//! 1. **Statements:** the significant tokens are split at periods. A colon
//!    makes a chained statement; its parts (separated by commas) are parsed
//!    each together with the shared head, as if they were written out.
//! 2. **Grammar:** each statement is matched against the grammars of the
//!    statement kinds that can start with its first word, then against those
//!    that start with a name (assignments, calls). The first full match
//!    decides the statement kind and its inner structure. A statement that
//!    matches no grammar keeps its most likely kind and an error node with
//!    its tokens.
//! 3. **Blocks:** statements that open, continue and close blocks (`IF`,
//!    `ELSEIF`, `ENDIF`, `METHOD`, …) are nested into block, clause and body
//!    nodes. Unbalanced blocks are closed with an error, without discarding
//!    the rest of the tree.

pub mod ast;
mod blocks;
mod expr;
mod grammar;
mod kind;
pub mod macros;
mod matcher;
mod sql;

pub use kind::{Abap, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::SyntaxError;
use crate::event::{self, Event, Piece};
use abap_syntax::abap::{self as lexer, TokenKind as L};
use abap_syntax::{SourceText, Span, TokenKind as _};
use blocks::Blocks;
use grammar::Grammar;
use matcher::{Matcher, Tok, plain_kind};
use rowan::GreenNode;
use std::collections::HashSet;

/// The result of parsing an ABAP source: a lossless syntax tree and the
/// syntax errors found while lexing and parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parse {
    green: GreenNode,
    errors: Vec<SyntaxError>,
}

impl Parse {
    /// The root node, of kind [`SyntaxKind::SourceFile`].
    pub fn syntax(&self) -> SyntaxNode {
        SyntaxNode::new_root(self.green.clone())
    }

    pub fn green(&self) -> &GreenNode {
        &self.green
    }

    /// The typed view of the root node.
    pub fn source_file(&self) -> ast::SourceFile {
        ast::SourceFile::from_root(self.syntax())
    }

    /// Syntax errors, sorted by position.
    pub fn errors(&self) -> &[SyntaxError] {
        &self.errors
    }
}

/// What an ABAP source contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    /// An ABAP program, class, interface, function group or include.
    #[default]
    Program,
    /// The flow logic of a dynpro (`*.screen_NNNN.abap` in abapGit).
    FlowLogic,
}

/// Parses an ABAP program source. Never fails; see [`Parse::errors`].
pub fn parse(src: &SourceText) -> Parse {
    parse_with(src, Mode::Program)
}

/// Parses an ABAP source of the given kind.
pub fn parse_with(src: &SourceText, mode: Mode) -> Parse {
    let lexed = lexer::lex(src);
    parse_lexed(src.text(), &lexed, mode)
}

/// Parses an ABAP program source that may call macros defined elsewhere,
/// such as in an include of the same program: statements that start with
/// one of `macros` (lower case) are macro calls.
pub fn parse_with_macros(src: &SourceText, macros: &HashSet<String>) -> Parse {
    let lexed = lexer::lex(src);
    parse_lexed_with(src.text(), &lexed, Mode::Program, macros)
}

/// Parses an already lexed ABAP source.
pub fn parse_lexed(text: &str, lexed: &lexer::Lexed, mode: Mode) -> Parse {
    parse_lexed_with(text, lexed, mode, &HashSet::new())
}

fn parse_lexed_with(
    text: &str,
    lexed: &lexer::Lexed,
    mode: Mode,
    external: &HashSet<String>,
) -> Parse {
    let mut errors: Vec<SyntaxError> = lexed
        .errors
        .iter()
        .map(|e| SyntaxError::new(e.to_string(), e.span))
        .collect();
    let pieces: Vec<Piece> = lexed
        .tokens
        .iter()
        .map(|t| Piece {
            kind: plain_kind(t.kind, t.span.text(text)) as u16,
            span: t.span,
        })
        .collect();

    let toks = significant(lexed);
    let raw = split(&toks);
    let g = match mode {
        Mode::Program => grammar::grammar(),
        Mode::FlowLogic => grammar::flow_grammar(),
    };
    let mut macros = macro_names(text, &toks, &raw);
    macros.extend(external.iter().cloned());
    let mut p = StatementParser {
        g,
        text,
        macros,
        errors: &mut errors,
        events: Vec::with_capacity(toks.len() * 3),
    };
    let mut blocks = Blocks::default();
    for r in &raw {
        p.statement(&toks, r, &mut blocks);
    }
    blocks.finish_all(&mut p.events, p.errors);

    let trivia = event::TriviaKinds {
        whitespace: SyntaxKind::Whitespace as u16,
        comments: &[
            SyntaxKind::QuoteComment as u16,
            SyntaxKind::DocComment as u16,
            SyntaxKind::PseudoComment as u16,
            SyntaxKind::Pragma as u16,
        ],
    };
    let green = event::build(
        text,
        &pieces,
        &p.events,
        SyntaxKind::SourceFile as u16,
        &trivia,
    );
    errors.sort_by_key(|e| (e.span.start, e.span.end));
    Parse { green, errors }
}

/// The tokens the grammar sees: everything but trivia, pragmas and opaque
/// bodies, with a flag for "no blank before".
fn significant(lexed: &lexer::Lexed) -> Vec<Tok> {
    let mut out = Vec::with_capacity(lexed.tokens.len() / 2);
    for (i, t) in lexed.tokens.iter().enumerate() {
        if t.kind.is_trivia() || matches!(t.kind, L::Pragma | L::Opaque) {
            continue;
        }
        out.push(Tok {
            kind: t.kind,
            span: t.span,
            glued: lexed.is_glued(i),
        });
    }
    out
}

/// One statement in the token list: `start..end` without the period.
#[derive(Debug, Clone)]
struct Raw {
    start: usize,
    end: usize,
    period: Option<usize>,
    colon: Option<usize>,
    commas: Vec<usize>,
}

fn split(toks: &[Tok]) -> Vec<Raw> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let start = i;
        let mut colon = None;
        let mut colon_depth = 0u32;
        let mut commas = Vec::new();
        let mut depth = 0u32;
        while i < toks.len() && toks[i].kind != L::Period {
            match toks[i].kind {
                L::LParen | L::LBracket => depth += 1,
                L::RParen | L::RBracket => depth = depth.saturating_sub(1),
                L::Colon if colon.is_none() => {
                    colon = Some(i);
                    colon_depth = depth;
                }
                L::Comma if colon.is_some() && depth == colon_depth => commas.push(i),
                _ => {}
            }
            i += 1;
        }
        let period = (i < toks.len()).then_some(i);
        out.push(Raw {
            start,
            end: i,
            period,
            colon,
            commas,
        });
        i += 1;
    }
    out
}

/// Names of the macros defined in the source (`DEFINE name.`), lower case.
fn macro_names(text: &str, toks: &[Tok], raw: &[Raw]) -> HashSet<String> {
    raw.iter()
        .filter(|r| r.end >= r.start + 2)
        .filter(|r| toks[r.start].span.text(text).eq_ignore_ascii_case("DEFINE"))
        .map(|r| toks[r.start + 1].span.text(text).to_ascii_lowercase())
        .collect()
}

struct StatementParser<'a> {
    g: &'static Grammar,
    text: &'a str,
    macros: HashSet<String>,
    errors: &'a mut Vec<SyntaxError>,
    events: Vec<Event>,
}

/// A parsed statement: its kind and the events of its content (without the
/// statement node itself).
struct Parsed {
    kind: SyntaxKind,
    events: Vec<Event>,
}

impl StatementParser<'_> {
    fn statement(&mut self, toks: &[Tok], r: &Raw, blocks: &mut Blocks) {
        let span = Span::new(
            toks.get(r.start).map_or(0, |t| t.span.start),
            toks.get(r.period.unwrap_or(r.end).min(toks.len().saturating_sub(1)))
                .map_or(0, |t| t.span.end),
        );
        if r.period.is_none() {
            let at = toks.get(r.end.saturating_sub(1)).map_or(span, |t| t.span);
            self.errors.push(SyntaxError::new(
                "statement is not closed with a period",
                Span::empty(at.end),
            ));
        }
        match r.colon {
            None => {
                let parsed = self.parse_one(&toks[r.start..r.end]);
                let kind = parsed.kind;
                let start = self.events.len();
                self.events.push(Event::Start(kind as u16));
                self.events.extend(parsed.events);
                self.period(toks, r);
                self.events.push(Event::Finish);
                let stmt_events = self.events.split_off(start);
                let is_loop = blocks::is_loop_select(kind, self.text, &toks[r.start..r.end]);
                blocks.statement(
                    kind,
                    is_loop,
                    span,
                    stmt_events,
                    &mut self.events,
                    self.errors,
                );
            }
            Some(colon) => {
                let start = self.events.len();
                let kinds = self.chain(toks, r, colon);
                let stmt_events = self.events.split_off(start);
                // A chain with one part (`METHOD: m.`) takes part in block
                // structure like the statement it stands for.
                match kinds.as_slice() {
                    [kind] => blocks.statement(
                        *kind,
                        false,
                        span,
                        stmt_events,
                        &mut self.events,
                        self.errors,
                    ),
                    _ => blocks.leaf(stmt_events, &mut self.events),
                }
            }
        }
    }

    fn period(&mut self, toks: &[Tok], r: &Raw) {
        if let Some(p) = r.period {
            self.events.push(Event::Token {
                kind: SyntaxKind::Period as u16,
                span: toks[p].span,
            });
        }
    }

    fn chain(&mut self, toks: &[Tok], r: &Raw, colon: usize) -> Vec<SyntaxKind> {
        let mut kinds = Vec::new();
        let head = &toks[r.start..colon];
        let mut bounds = vec![colon];
        bounds.extend(&r.commas);
        bounds.push(r.end);
        self.events.push(Event::Start(SyntaxKind::ChainStmt as u16));
        let colon_at = toks[colon].span.start;
        for (n, w) in bounds.windows(2).enumerate() {
            let part = &toks[w[0] + 1..w[1]];
            let mut virt = Vec::with_capacity(head.len() + part.len());
            virt.extend_from_slice(head);
            virt.extend_from_slice(part);
            let parsed = self.parse_one(&virt);
            kinds.push(parsed.kind);
            let (head_events, part_events, open) = split_events(&parsed.events, colon_at);
            if n == 0 {
                self.events.push(Event::Start(SyntaxKind::ChainHead as u16));
                self.events.extend_from_slice(head_events);
                for _ in 0..open.len() {
                    self.events.push(Event::Finish);
                }
                self.events.push(Event::Finish);
                self.events.push(Event::Token {
                    kind: SyntaxKind::Colon as u16,
                    span: toks[colon].span,
                });
            } else {
                self.events.push(Event::Token {
                    kind: SyntaxKind::Comma as u16,
                    span: toks[w[0]].span,
                });
            }
            if part.is_empty() {
                self.errors.push(SyntaxError::new(
                    "empty part of a chained statement",
                    Span::empty(toks[w[0]].span.end),
                ));
            }
            self.events.push(Event::Start(parsed.kind as u16));
            for kind in open {
                self.events.push(Event::Start(kind));
            }
            self.events.extend_from_slice(part_events);
            self.events.push(Event::Finish);
        }
        self.period(toks, r);
        self.events.push(Event::Finish);
        kinds
    }

    /// Parses the tokens of one statement (without the period).
    fn parse_one(&mut self, toks: &[Tok]) -> Parsed {
        let Some(first) = toks.first() else {
            return Parsed {
                kind: SyntaxKind::EmptyStmt,
                events: Vec::new(),
            };
        };
        let first_word = (first.kind == L::Word).then(|| first.span.text(self.text));
        let mut m = Matcher::new(self.g, self.text, toks);
        if first_word.is_some_and(|w| self.macros.contains(&w.to_ascii_lowercase())) {
            m.bump(SyntaxKind::Ident);
            while !m.at_end() {
                m.bump_plain();
            }
            return Parsed {
                kind: SyntaxKind::MacroCallStmt,
                events: m.events,
            };
        }
        // `refresh( x ).` calls a method; no statement keyword is followed
        // by a parenthesis without a space
        let call =
            first_word.is_some() && toks.get(1).is_some_and(|t| t.kind == L::LParen && t.glued);
        let mut best: Option<(usize, SyntaxKind)> = None;
        for i in self.g.candidates(first_word) {
            let (kind, root) = self.g.statements[i];
            if call && first_word.is_some_and(|w| self.g.starts_with_keyword(i, w)) {
                continue;
            }
            m.reset();
            m.furthest = 0;
            if m.node(root) && m.at_end() {
                return Parsed {
                    kind,
                    events: m.events,
                };
            }
            let keyed = first_word.is_some_and(|w| self.g.starts_with_keyword(i, w));
            if keyed && best.is_none_or(|b| m.furthest > b.0) {
                best = Some((m.furthest, kind));
            }
        }
        // No grammar matches: keep the kind of the grammar that got
        // furthest, and report where it stopped.
        let guess = best.map(|b| b.1);
        let at = best.map_or(0, |b| b.0).min(toks.len());
        let message = match toks.get(at) {
            Some(t) => format!("unexpected `{}`", t.span.text(self.text)),
            None => "incomplete statement".to_string(),
        };
        let span = toks
            .get(at)
            .map_or_else(|| Span::empty(toks[toks.len() - 1].span.end), |t| t.span);
        let statement = match guess {
            Some(k) => format!("{} statement", statement_name(k)),
            None => "statement".to_string(),
        };
        self.errors
            .push(SyntaxError::new(format!("{statement}: {message}"), span));
        m.reset();
        let kind = match guess {
            Some(k) => {
                m.bump(SyntaxKind::Keyword);
                k
            }
            None => SyntaxKind::UnknownStmt,
        };
        m.bump_rest_as_error();
        Parsed {
            kind,
            events: m.events,
        }
    }
}

/// `IfStmt` → `IF`, `ReadTableStmt` → `READ TABLE`.
fn statement_name(kind: SyntaxKind) -> String {
    let name = format!("{kind:?}");
    let name = name.strip_suffix("Stmt").unwrap_or(&name);
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push(' ');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// Splits the events of a chain part (parsed together with the chain head)
/// at the colon: the events of the head, the events of the part, and the
/// kinds of the nodes that start in the head and continue into the part.
fn split_events(events: &[Event], colon_at: u32) -> (&[Event], &[Event], Vec<u16>) {
    let last_head = events
        .iter()
        .rposition(|e| matches!(e, Event::Token { span, .. } if span.start < colon_at));
    let mut cut = match last_head {
        Some(i) => i + 1,
        None => 0,
    };
    while matches!(events.get(cut), Some(Event::Finish)) && last_head.is_some() {
        cut += 1;
    }
    let mut open = Vec::new();
    for e in &events[..cut] {
        match e {
            Event::Start(k) => open.push(*k),
            Event::Finish => {
                open.pop();
            }
            Event::Token { .. } => {}
        }
    }
    (&events[..cut], &events[cut..], open)
}
