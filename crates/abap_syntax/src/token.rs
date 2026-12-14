//! The lossless token model shared by all lexers.
//!
//! A lexer turns a source into a [`Lexed`] value: a list of tokens that covers
//! every byte exactly once, in source order. Whitespace, line breaks and
//! comments are tokens too ("trivia"); [`TokenKind::is_trivia`] tells them
//! apart. Lexing never fails: problems are collected in [`Lexed::errors`].

use crate::span::Span;
use std::fmt;

/// The comment forms of all supported languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommentSyntax {
    /// ABAP `*` comment in column 1.
    AbapStar,
    /// ABAP `"` comment.
    AbapQuote,
    /// ABAP Doc `"!`.
    AbapDoc,
    /// ABAP pseudo-comment `"#EC`.
    AbapPseudo,
    /// CDS `//` or `--` comment.
    CdsLine,
    /// CDS `/* */` comment.
    CdsBlock,
}

/// Where a comment stands: behind a token on the same line, or on a line of
/// its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Placement {
    OwnLine,
    EndOfLine,
}

/// Implemented by the token kind enum of each language.
pub trait TokenKind: Copy + Eq + fmt::Debug {
    /// Whitespace, line break or comment.
    fn is_trivia(self) -> bool;
    /// The comment form, if this is a comment.
    fn comment(self) -> Option<CommentSyntax>;
    /// A line break. Exactly one LF; other blanks are whitespace.
    fn is_newline(self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token<K> {
    pub kind: K,
    pub span: Span,
}

impl<K> Token<K> {
    pub fn text(self, src: &str) -> &str {
        self.span.text(src)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexErrorKind {
    /// A `'…'` or `` `…` `` literal without its closing delimiter on the same
    /// line. The literal token ends at the line end.
    UnterminatedLiteral,
    /// A string template `|…|` without its closing `|`, or an embedded
    /// expression `{ … }` without its closing `}`.
    UnterminatedTemplate,
    /// A CDS block comment `/* …` without `*/`. The comment ends at the end
    /// of the source.
    UnterminatedComment,
    /// An AMDP method, `EXEC SQL` block or macro definition without its
    /// closing statement. Its body is lexed as ordinary ABAP.
    MissingBlockEnd { closer: &'static str },
}

/// A problem found while lexing. The span points at the start of the
/// offending construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            LexErrorKind::UnterminatedLiteral => f.write_str("unterminated literal"),
            LexErrorKind::UnterminatedTemplate => f.write_str("unterminated string template"),
            LexErrorKind::UnterminatedComment => f.write_str("unterminated block comment"),
            LexErrorKind::MissingBlockEnd { closer } => {
                write!(f, "missing {closer} for this block")
            }
        }
    }
}

/// The result of lexing one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed<K> {
    pub tokens: Vec<Token<K>>,
    pub errors: Vec<LexError>,
}

impl<K> Default for Lexed<K> {
    fn default() -> Self {
        Lexed {
            tokens: Vec::new(),
            errors: Vec::new(),
        }
    }
}

impl<K: TokenKind> Lexed<K> {
    /// Indices of all tokens that are not trivia.
    pub fn significant(&self) -> impl Iterator<Item = usize> + '_ {
        self.tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.kind.is_trivia())
            .map(|(i, _)| i)
    }

    /// Whether the token at `i` directly follows the previous token, without
    /// whitespace, line break or comment between them.
    pub fn is_glued(&self, i: usize) -> bool {
        i > 0 && !self.tokens[i - 1].kind.is_trivia()
    }

    /// Placement of the comment at `i`: [`Placement::EndOfLine`] when a token
    /// that is not trivia precedes it on the same line.
    pub fn placement(&self, i: usize) -> Placement {
        for t in self.tokens[..i].iter().rev() {
            if t.kind.is_newline() {
                break;
            }
            if !t.kind.is_trivia() {
                return Placement::EndOfLine;
            }
        }
        Placement::OwnLine
    }
}
