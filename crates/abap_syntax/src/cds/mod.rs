//! The CDS family (DDLS, DDLX, DCL, BDEF, SRVD): token kinds and the lexer.

mod lexer;

pub use lexer::lex;

use crate::token::{self, CommentSyntax};

pub type Token = token::Token<TokenKind>;
pub type Lexed = token::Lexed<TokenKind>;

/// The languages of the CDS family. They share one lexer; they differ in
/// whether `--` starts a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// Data definition (`.ddls.asddls`).
    Ddls,
    /// Metadata extension (`.ddlx.asddlxs`).
    Ddlx,
    /// Access control (`.dcls.asdcls`).
    Dcl,
    /// Behavior definition (`.bdef.asbdef`).
    Bdef,
    /// Service definition (`.srvd.srvdsrv`).
    Srvd,
}

impl Dialect {
    /// Whether `--` starts a line comment.
    pub fn dash_comments(self) -> bool {
        matches!(self, Dialect::Ddls | Dialect::Ddlx | Dialect::Dcl)
    }
}

/// CDS token kinds. The values are stable within a release, so that a syntax
/// tree can store them as raw `u16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum TokenKind {
    /// Blanks, tabs and stray carriage returns.
    Whitespace = 0,
    /// One LF.
    Newline,
    /// `//` comment, or `--` in DDLS, DDLX and DCL, up to the line end.
    LineComment,
    /// `/* … */` comment.
    BlockComment,
    /// Identifier or keyword, optionally with namespace prefixes:
    /// `/DMO/I_Travel`.
    Ident,
    /// `$` followed by an identifier: `$projection`, `$parameters`.
    DollarIdent,
    /// `#` followed by an identifier: enum value `#TEXT`.
    EnumValue,
    /// String literal `'…'`.
    String,
    /// Number literal.
    Number,
    /// `@` (annotation start).
    At,
    /// `@<` (post-annotation start).
    AtLt,
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Semicolon,
    Comma,
    Dot,
    Colon,
    /// Any other punctuation or operator character: `= < > ! + - * /` and so
    /// on, one character per token.
    Punct,
}

impl token::TokenKind for TokenKind {
    fn is_trivia(self) -> bool {
        self <= TokenKind::BlockComment
    }

    fn comment(self) -> Option<CommentSyntax> {
        match self {
            TokenKind::LineComment => Some(CommentSyntax::CdsLine),
            TokenKind::BlockComment => Some(CommentSyntax::CdsBlock),
            _ => None,
        }
    }

    fn is_newline(self) -> bool {
        self == TokenKind::Newline
    }
}
