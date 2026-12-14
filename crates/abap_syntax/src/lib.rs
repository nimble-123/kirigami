//! Syntax primitives for ABAP and the CDS family, shared by kirigami and
//! origami.
//!
//! - [`SourceText`] decodes a file (UTF-8, byte-order mark, line endings) and
//!   [`LineIndex`] maps byte offsets to line and column.
//! - [`abap::lex`] and [`cds::lex`] split a source into a lossless token
//!   stream: whitespace and comments are tokens too, so the concatenation of
//!   all token texts is the source. The lexers never fail; problems such as an
//!   unterminated literal are reported as [`LexError`]s next to the tokens.
//! - [`pragma`] reads pragmas (`##NAME[…]`) and pseudo-comments (`"#EC …`).
//! - [`Diagnostic`] and [`Severity`] are the common diagnostic types.
//!
//! The lexers know no keywords: ABAP has no reserved words, so whether a word
//! is a keyword is decided by a parser in context.
//!
//! All offsets are byte offsets into the normalized text of a
//! [`SourceText`] and fit in a `u32`; [`SourceText::decode`] rejects larger
//! inputs.

pub mod abap;
pub mod cds;
pub mod diagnostic;
pub mod pragma;
pub mod source;
pub mod span;
pub mod token;

pub use diagnostic::{Diagnostic, Severity};
pub use source::{DecodeError, LineEnding, LineIndex, Position, SourceText};
pub use span::Span;
pub use token::{CommentSyntax, LexError, LexErrorKind, Lexed, Placement, Token, TokenKind};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctest;
