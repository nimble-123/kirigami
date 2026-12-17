//! Interprets the compiled grammar on the tokens of one statement and emits
//! parser events.

use super::SyntaxKind as K;
use super::grammar::Grammar;
use super::grammar::builtin::Builtin;
use super::grammar::dsl::{Node, NodeId};
use crate::event::{Event, TOMBSTONE};
use abap_syntax::Span;
use abap_syntax::abap::TokenKind as L;
use std::collections::HashMap;

/// A significant token of a statement: not trivia, not a pragma.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tok {
    pub kind: L,
    pub span: Span,
    /// No whitespace, line break or comment before this token.
    pub glued: bool,
}

/// Recursion limit for grammar rules and expressions, so that deeply nested
/// input cannot exhaust the stack.
const MAX_DEPTH: u32 = 200;

/// The state to restore when an alternative fails.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    pos: usize,
    events: usize,
}

/// A started node whose kind is decided when it is completed.
pub(crate) struct Marker(usize);

pub(crate) struct Matcher<'a> {
    pub g: &'a Grammar,
    pub text: &'a str,
    pub toks: &'a [Tok],
    pub pos: usize,
    pub events: Vec<Event>,
    /// The furthest token any attempt reached, for error messages.
    pub furthest: usize,
    depth: u32,
    /// Bracketed conditions that failed or were taken back, by position of
    /// the `(` and depth, with the furthest token the attempt reached. The
    /// outcome depends only on these, so a retry from another alternative
    /// is skipped; without this, nested brackets backtrack exponentially.
    pub failed_paren_conds: HashMap<(usize, u32), usize>,
}

impl<'a> Matcher<'a> {
    pub fn new(g: &'a Grammar, text: &'a str, toks: &'a [Tok]) -> Matcher<'a> {
        Matcher {
            g,
            text,
            toks,
            pos: 0,
            events: Vec::new(),
            furthest: 0,
            depth: 0,
            failed_paren_conds: HashMap::new(),
        }
    }

    pub fn depth(&self) -> u32 {
        self.depth
    }

    pub fn reset(&mut self) {
        self.pos = 0;
        self.events.clear();
        self.depth = 0;
    }

    // ---- token access --------------------------------------------------

    pub fn peek(&self) -> Option<Tok> {
        self.toks.get(self.pos).copied()
    }

    pub fn nth(&self, n: usize) -> Option<Tok> {
        self.toks.get(self.pos + n).copied()
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }

    pub fn text_of(&self, t: Tok) -> &'a str {
        let text: &'a str = self.text;
        t.span.text(text)
    }

    /// The text of the token `n` ahead, if it is a word.
    pub fn word(&self, n: usize) -> Option<&'a str> {
        let t = self.nth(n)?;
        (t.kind == L::Word).then(|| self.text_of(t))
    }

    /// Whether the token `n` ahead is the word `w` (any case).
    pub fn is_word(&self, n: usize, w: &str) -> bool {
        self.word(n).is_some_and(|x| x.eq_ignore_ascii_case(w))
    }

    pub fn is_kind(&self, n: usize, kind: L) -> bool {
        self.nth(n).is_some_and(|t| t.kind == kind)
    }

    /// Whether the token `n` ahead is glued to the token before it.
    pub fn glued(&self, n: usize) -> bool {
        self.nth(n).is_some_and(|t| t.glued)
    }

    // ---- events --------------------------------------------------------

    pub fn mark(&self) -> Mark {
        Mark {
            pos: self.pos,
            events: self.events.len(),
        }
    }

    pub fn restore(&mut self, m: Mark) {
        self.pos = m.pos;
        self.events.truncate(m.events);
    }

    pub fn start(&mut self) -> Marker {
        self.events.push(Event::Start(TOMBSTONE));
        Marker(self.events.len() - 1)
    }

    pub fn complete(&mut self, m: Marker, kind: K) {
        self.events[m.0] = Event::Start(kind as u16);
        self.events.push(Event::Finish);
    }

    /// Drops a started node; its content stays where it is.
    pub fn abandon(&mut self, m: Marker) {
        // A tombstone start needs a matching finish so that the builder's
        // stack stays balanced.
        debug_assert!(matches!(self.events[m.0], Event::Start(TOMBSTONE)));
        self.events.push(Event::Finish);
    }

    /// Emits the current token with `kind`.
    pub fn bump(&mut self, kind: K) {
        if let Some(t) = self.peek() {
            self.token(kind, t.span);
            self.pos += 1;
            self.furthest = self.furthest.max(self.pos);
        }
    }

    pub fn token(&mut self, kind: K, span: Span) {
        if !span.is_empty() {
            self.events.push(Event::Token {
                kind: kind as u16,
                span,
            });
        }
    }

    /// Emits the current token with the tree kind that matches its lexer
    /// kind.
    pub fn bump_plain(&mut self) {
        if let Some(t) = self.peek() {
            let kind = plain_kind(t.kind, self.text_of(t));
            self.bump(kind);
        }
    }

    /// Emits all remaining tokens of the statement into an error node.
    pub fn bump_rest_as_error(&mut self) {
        if self.at_end() {
            return;
        }
        let m = self.start();
        while !self.at_end() {
            self.bump(K::Word);
        }
        self.complete(m, K::Error);
    }

    // ---- grammar interpretation ----------------------------------------

    /// Matches the grammar node `id` at the current position. On failure the
    /// position and the events are unchanged.
    pub fn node(&mut self, id: NodeId) -> bool {
        if self.depth >= MAX_DEPTH {
            return false;
        }
        self.depth += 1;
        let start = self.mark();
        let ok = self.node_inner(id);
        if !ok {
            self.restore(start);
        }
        self.depth -= 1;
        ok
    }

    fn node_inner(&mut self, id: NodeId) -> bool {
        let g = self.g;
        match g.compiled.node(id) {
            Node::Keyword(k) => {
                if self.is_word(0, k) {
                    self.bump(K::Keyword);
                    true
                } else {
                    false
                }
            }
            Node::Punct(p) => match self.peek() {
                Some(t) if self.text_of(t) == &**p => {
                    let kind = plain_kind(t.kind, p);
                    self.bump(kind);
                    true
                }
                _ => false,
            },
            Node::Glued => self.glued(0),
            Node::Builtin(b) => self.builtin(*b),
            Node::Rule(r) => {
                let rule = &g.compiled.rules[*r as usize];
                match rule.kind {
                    Some(kind) => {
                        let m = self.start();
                        if self.node(rule.body) {
                            self.complete(m, kind);
                            true
                        } else {
                            false
                        }
                    }
                    None => self.node(rule.body),
                }
            }
            Node::Seq(items) => items.iter().all(|&i| self.node(i)),
            Node::Alt(items) => items.iter().any(|&i| self.node(i)),
            Node::Opt(i) => {
                self.node(*i);
                true
            }
            Node::Star(i) => {
                self.repeat(*i);
                true
            }
            Node::Plus(i) => {
                if !self.node(*i) {
                    return false;
                }
                self.repeat(*i);
                true
            }
            Node::Not(i) => {
                let m = self.mark();
                let found = self.node(*i);
                self.restore(m);
                !found
            }
            Node::And(i) => {
                let m = self.mark();
                let found = self.node(*i);
                self.restore(m);
                found
            }
        }
    }

    fn repeat(&mut self, i: NodeId) {
        loop {
            let before = self.pos;
            if !self.node(i) || self.pos == before {
                break;
            }
        }
    }

    /// Matches the named rule `name`.
    pub fn rule(&mut self, name: &str) -> bool {
        match self.g.compiled.by_name.get(name) {
            Some(&r) => {
                let rule = &self.g.compiled.rules[r as usize];
                let (kind, body) = (rule.kind, rule.body);
                let m = self.start();
                if self.node(body) {
                    match kind {
                        Some(k) => self.complete(m, k),
                        None => self.abandon(m),
                    }
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    fn builtin(&mut self, b: Builtin) -> bool {
        match b {
            Builtin::Id => self.id(),
            Builtin::Int => self.int(),
            Builtin::Lit => self.literal(),
            Builtin::Expr => self.expr(),
            Builtin::Cond => self.cond(),
            Builtin::Operand => self.operand(),
            Builtin::Target => self.target(),
            Builtin::Type => self.type_name(),
            Builtin::Dyn => self.dynamic(),
            Builtin::Any => {
                if self.at_end() {
                    false
                } else {
                    self.bump_plain();
                    true
                }
            }
            Builtin::Balanced => self.is_kind(0, L::LParen) && self.balanced(),
            Builtin::ParamGroups => self.param_groups(),
            Builtin::Pos => self.position(),
            Builtin::SqlCond => self.sql_cond(),
            Builtin::SqlExpr => self.sql_expr(),
            Builtin::SqlSource => self.sql_source(),
        }
    }

    /// Runs `f` with one more level of nesting; fails beyond the limit.
    pub fn nested(&mut self, f: impl FnOnce(&mut Self) -> bool) -> bool {
        if self.depth >= MAX_DEPTH {
            return false;
        }
        self.depth += 1;
        let m = self.mark();
        let ok = f(self);
        if !ok {
            self.restore(m);
        }
        self.depth -= 1;
        ok
    }
}

/// The tree kind of a lexer token when the parser does not give it a more
/// specific one.
pub(crate) fn plain_kind(kind: L, text: &str) -> K {
    match kind {
        L::Whitespace => K::Whitespace,
        L::Newline => K::Newline,
        L::StarComment => K::StarComment,
        L::QuoteComment => K::QuoteComment,
        L::DocComment => K::DocComment,
        L::PseudoComment => K::PseudoComment,
        L::Word if is_operator_word(text) => K::Operator,
        L::Word => K::Word,
        L::CharLiteral => K::CharLiteral,
        L::StringLiteral => K::StringLiteral,
        L::TemplateFull => K::TemplateFull,
        L::TemplateHead => K::TemplateHead,
        L::TemplateMiddle => K::TemplateMiddle,
        L::TemplateTail => K::TemplateTail,
        L::Period => K::Period,
        L::Comma => K::Comma,
        L::Colon => K::Colon,
        L::LParen => K::LParen,
        L::RParen => K::RParen,
        L::LBracket => K::LBracket,
        L::RBracket => K::RBracket,
        L::LBrace => K::LBrace,
        L::RBrace => K::RBrace,
        L::At => K::At,
        L::Selector => K::Selector,
        L::Pragma => K::Pragma,
        L::Opaque => K::Opaque,
    }
}

/// A word made only of operator characters: `=`, `<>`, `+`, `**`, `?=`, `#`.
pub(crate) fn is_operator_word(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| b"=<>+-*/?&#!".contains(&c))
}
