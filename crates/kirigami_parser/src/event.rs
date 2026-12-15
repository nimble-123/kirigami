//! Parser events and the tree builder shared by the ABAP and CDS parsers.
//!
//! A parser does not build the tree directly. It emits [`Event`]s for the
//! tokens it understood (with their byte range and tree kind) and for the
//! nodes around them. [`build`] then walks the lexer tokens and the events
//! together: every byte that no event claims (whitespace, comments, pragmas,
//! opaque bodies, …) is inserted as a token of the kind the lexer gave it.
//! So the tree is lossless whatever the parser did: it always covers the
//! whole source exactly once.

use abap_syntax::Span;
use rowan::{GreenNode, GreenNodeBuilder};

/// Placeholder kind of a node start that was abandoned; the builder skips it
/// together with its finish.
pub(crate) const TOMBSTONE: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// Opens a node. A start with kind [`TOMBSTONE`] is ignored.
    Start(u16),
    /// Closes the innermost open node.
    Finish,
    /// A token: the bytes `span` of the source, with a tree kind.
    Token { kind: u16, span: Span },
}

/// A lexer token as the builder needs it: its byte range and the tree kind
/// it gets when no event claims it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Piece {
    pub kind: u16,
    pub span: Span,
}

/// Builds the green tree for `text` from the lexer `pieces` (covering the text
/// without gaps) and the parser `events`. Unbalanced events are tolerated:
/// extra finishes are ignored, nodes still open at the end are closed. Bytes
/// claimed twice are emitted once.
/// The trivia kinds of a language, as the builder needs them.
pub(crate) struct TriviaKinds {
    pub whitespace: u16,
    pub comments: &'static [u16],
}

pub(crate) fn build(
    text: &str,
    pieces: &[Piece],
    events: &[Event],
    root: u16,
    trivia: &TriviaKinds,
) -> GreenNode {
    // For every start event: the offset of the first token inside it, so that
    // trivia before the node goes before the node, not into it.
    let mut next_token = vec![u32::MAX; events.len()];
    let mut next = text.len() as u32;
    for (i, e) in events.iter().enumerate().rev() {
        if let Event::Token { span, .. } = e {
            next = span.start;
        }
        next_token[i] = next;
    }

    let mut b = Builder {
        text,
        pieces,
        piece: 0,
        cursor: 0,
        whitespace: trivia.whitespace,
        comments: trivia.comments,
        inner: GreenNodeBuilder::new(),
    };
    b.inner.start_node(rowan::SyntaxKind(root));
    let mut open: Vec<bool> = Vec::new(); // true = real node, false = tombstone
    for (i, e) in events.iter().enumerate() {
        match *e {
            Event::Start(kind) => {
                if kind == TOMBSTONE {
                    open.push(false);
                    continue;
                }
                b.gap(next_token[i]);
                b.inner.start_node(rowan::SyntaxKind(kind));
                open.push(true);
            }
            Event::Finish => {
                if open.pop() == Some(true) {
                    b.line_end_comments();
                    b.inner.finish_node();
                }
            }
            Event::Token { kind, span } => {
                b.gap(span.start);
                b.token(kind, span.end);
            }
        }
    }
    for real in open.into_iter().rev() {
        if real {
            b.inner.finish_node();
        }
    }
    b.gap(text.len() as u32);
    b.inner.finish_node();
    b.inner.finish()
}

struct Builder<'a> {
    text: &'a str,
    pieces: &'a [Piece],
    piece: usize,
    cursor: u32,
    whitespace: u16,
    comments: &'static [u16],
    inner: GreenNodeBuilder<'static>,
}

impl Builder<'_> {
    /// Emits the bytes from the cursor up to `until` as lexer tokens, split at
    /// lexer token boundaries.
    fn gap(&mut self, until: u32) {
        let until = until.min(self.text.len() as u32);
        while self.cursor < until {
            let Some(p) = self.pieces.get(self.piece).copied() else {
                return;
            };
            if p.span.end <= self.cursor {
                self.piece += 1;
                continue;
            }
            let end = p.span.end.min(until);
            self.emit(p.kind, end);
        }
    }

    /// Emits blanks and comments that follow on the same line, if there is a
    /// comment and nothing else follows on that line: a comment behind a
    /// statement belongs to the statement, a pragma between a name and the
    /// rest of the statement (`METHOD run ##NEEDED.`) does not belong to
    /// the name.
    fn line_end_comments(&mut self) {
        let mut until = None;
        let mut line_ends = true;
        for p in self.pieces.get(self.piece..).unwrap_or(&[]) {
            if p.span.end <= self.cursor {
                continue;
            }
            if p.kind == self.whitespace {
                if p.span.text(self.text).contains('\n') {
                    line_ends = true;
                    break;
                }
                continue;
            }
            if self.comments.contains(&p.kind) {
                until = Some(p.span.end);
                line_ends = false;
                continue;
            }
            break;
        }
        // a comment runs to the end of its line; a pragma may be followed
        // by more of the statement
        let last_ends_line = until.is_some_and(|end| {
            self.text[end as usize..]
                .chars()
                .next()
                .is_none_or(|c| c == '\n' || c == '\r')
        });
        if let Some(end) = until.filter(|_| line_ends || last_ends_line) {
            self.gap(end);
        }
    }

    /// Emits the bytes from the cursor up to `end` as one token of `kind`.
    fn token(&mut self, kind: u16, end: u32) {
        let end = end.min(self.text.len() as u32);
        if end > self.cursor {
            self.emit(kind, end);
        }
    }

    fn emit(&mut self, kind: u16, end: u32) {
        let mut end = end as usize;
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        let start = self.cursor as usize;
        self.inner
            .token(rowan::SyntaxKind(kind), &self.text[start..end]);
        self.cursor = end as u32;
        while self
            .pieces
            .get(self.piece)
            .is_some_and(|p| p.span.end <= self.cursor)
        {
            self.piece += 1;
        }
    }
}
