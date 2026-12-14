//! ABAP: token kinds and the lexer.

mod lexer;
mod verbatim;

pub use lexer::lex;

use crate::token::{self, CommentSyntax};

pub type Token = token::Token<TokenKind>;
pub type Lexed = token::Lexed<TokenKind>;

/// ABAP token kinds. The values are stable within a release, so that a syntax
/// tree can store them as raw `u16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum TokenKind {
    /// Blanks, tabs and stray carriage returns.
    Whitespace = 0,
    /// One LF.
    Newline,
    /// `*` comment in column 1, up to the line end.
    StarComment,
    /// `"` comment, up to the line end.
    QuoteComment,
    /// ABAP Doc comment `"!`.
    DocComment,
    /// Pseudo-comment `"#EC …`.
    PseudoComment,
    /// Any run of characters that is not punctuation: keywords, identifiers,
    /// numbers, operators such as `=` or `+`, `/NS/NAME`, `%cid`, `<fs>`,
    /// `!name`, `ls_struc-comp`, `END-OF-DEFINITION`. The component selector
    /// `-` is not split; that is the parser's job.
    Word,
    /// Character literal `'…'`.
    CharLiteral,
    /// String literal `` `…` ``.
    StringLiteral,
    /// A complete string template without embedded expressions: `|…|`.
    TemplateFull,
    /// Template part up to the first embedded expression: `|…{`.
    TemplateHead,
    /// Template part between two embedded expressions: `}…{`.
    TemplateMiddle,
    /// Template part after the last embedded expression: `}…|`.
    TemplateTail,
    Period,
    Comma,
    Colon,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    /// `@` host-expression prefix.
    At,
    /// Component and selector operators between names: `->`, `=>`, `~`.
    Selector,
    /// Pragma `##NAME` or `##NAME[…]…`.
    Pragma,
    /// Body of an AMDP method, `EXEC SQL` block or macro definition, kept as
    /// one token from directly after the opener's period up to the closer.
    Opaque,
}

impl TokenKind {
    pub fn is_template(self) -> bool {
        matches!(
            self,
            TokenKind::TemplateFull
                | TokenKind::TemplateHead
                | TokenKind::TemplateMiddle
                | TokenKind::TemplateTail
        )
    }
}

impl token::TokenKind for TokenKind {
    fn is_trivia(self) -> bool {
        self <= TokenKind::PseudoComment
    }

    fn comment(self) -> Option<CommentSyntax> {
        match self {
            TokenKind::StarComment => Some(CommentSyntax::AbapStar),
            TokenKind::QuoteComment => Some(CommentSyntax::AbapQuote),
            TokenKind::DocComment => Some(CommentSyntax::AbapDoc),
            TokenKind::PseudoComment => Some(CommentSyntax::AbapPseudo),
            _ => None,
        }
    }

    fn is_newline(self) -> bool {
        self == TokenKind::Newline
    }
}
