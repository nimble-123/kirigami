//! Lossless, error-tolerant lexer for the CDS family.
//!
//! Identifiers are `[A-Za-z_][A-Za-z0-9_]*` with optional namespace prefixes
//! (`/DMO/I_Travel`). `$name` and `#NAME` are single tokens. `.` is a separate
//! token between path steps.

use super::{Dialect, Lexed, Token, TokenKind};
use crate::source::SourceText;
use crate::span::Span;
use crate::token::{LexError, LexErrorKind};

fn ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

fn ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn is_blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r')
}

/// Lexes a source of the CDS family. Never fails; problems are in
/// [`Lexed::errors`].
///
/// [`Lexed::errors`]: crate::token::Lexed::errors
pub fn lex(src: &SourceText, dialect: Dialect) -> Lexed {
    let text = src.text();
    let b = text.as_bytes();
    let dashes = dialect.dash_comments();
    let mut out = Lexed {
        tokens: Vec::with_capacity(text.len() / 4),
        errors: Vec::new(),
    };
    let at = |k: usize| b.get(k).copied().unwrap_or(0);
    let error = |out: &mut Lexed, kind, k: usize| {
        out.errors.push(LexError {
            kind,
            span: Span::new(k as u32, k as u32 + 1),
        })
    };
    let mut i = 0usize;

    while i < b.len() {
        let c = b[i];
        let (kind, end) = match c {
            b'\n' => (TokenKind::Newline, i + 1),
            _ if is_blank(c) => {
                let mut j = i;
                while is_blank(at(j)) {
                    j += 1;
                }
                (TokenKind::Whitespace, j)
            }
            _ if (c == b'/' && at(i + 1) == b'/') || (dashes && c == b'-' && at(i + 1) == b'-') => {
                let mut end = b[i..]
                    .iter()
                    .position(|&x| x == b'\n')
                    .map_or(b.len(), |p| i + p);
                // Trailing blanks are whitespace, not comment text.
                while end > i + 2 && is_blank(b[end - 1]) {
                    end -= 1;
                }
                (TokenKind::LineComment, end)
            }
            b'/' if at(i + 1) == b'*' => match text[i + 2..].find("*/") {
                Some(p) => (TokenKind::BlockComment, i + 2 + p + 2),
                None => {
                    error(&mut out, LexErrorKind::UnterminatedComment, i);
                    (TokenKind::BlockComment, b.len())
                }
            },
            b'\'' => {
                let mut j = i + 1;
                loop {
                    match at(j) {
                        b'\'' if at(j + 1) == b'\'' => j += 2,
                        // `\'` and `\\` are escapes (`'Days\' Supply'`).
                        b'\\' if matches!(at(j + 1), b'\'' | b'\\') => j += 2,
                        b'\'' => break (TokenKind::String, j + 1),
                        b'\n' => {
                            error(&mut out, LexErrorKind::UnterminatedLiteral, i);
                            break (TokenKind::String, trim_end(b, i, j));
                        }
                        0 if j >= b.len() => {
                            error(&mut out, LexErrorKind::UnterminatedLiteral, i);
                            break (TokenKind::String, trim_end(b, i, b.len()));
                        }
                        _ => j += 1,
                    }
                }
            }
            b'@' if at(i + 1) == b'<' => (TokenKind::AtLt, i + 2),
            b'@' => (TokenKind::At, i + 1),
            b'{' => (TokenKind::LBrace, i + 1),
            b'}' => (TokenKind::RBrace, i + 1),
            b'(' => (TokenKind::LParen, i + 1),
            b')' => (TokenKind::RParen, i + 1),
            b'[' => (TokenKind::LBracket, i + 1),
            b']' => (TokenKind::RBracket, i + 1),
            b';' => (TokenKind::Semicolon, i + 1),
            b',' => (TokenKind::Comma, i + 1),
            b'.' if !at(i + 1).is_ascii_digit() => (TokenKind::Dot, i + 1),
            b':' => (TokenKind::Colon, i + 1),
            b'$' if ident_start(at(i + 1)) => (TokenKind::DollarIdent, scan_ident(b, i + 1)),
            b'#' if ident_start(at(i + 1)) => (TokenKind::EnumValue, scan_ident(b, i + 1)),
            b'/' if namespace_len(b, i) > 0 => {
                (TokenKind::Ident, scan_ident(b, i + namespace_len(b, i)))
            }
            _ if ident_start(c) => (TokenKind::Ident, scan_ident(b, i)),
            _ if c.is_ascii_digit() || c == b'.' => {
                let mut j = i;
                while at(j).is_ascii_digit() || at(j) == b'.' {
                    j += 1;
                }
                (TokenKind::Number, j)
            }
            _ => {
                // Keep multi-byte characters whole.
                let mut j = i + 1;
                while !text.is_char_boundary(j) {
                    j += 1;
                }
                (TokenKind::Punct, j)
            }
        };
        out.tokens.push(Token {
            kind,
            span: Span::new(i as u32, end as u32),
        });
        i = end;
    }
    out
}

/// End of an unterminated string at `end`, without trailing blanks, but at
/// least one byte after `start`.
fn trim_end(b: &[u8], start: usize, mut end: usize) -> usize {
    while end > start + 1 && is_blank(b[end - 1]) {
        end -= 1;
    }
    end
}

fn scan_ident(b: &[u8], mut j: usize) -> usize {
    while j < b.len() && ident_char(b[j]) {
        j += 1;
    }
    j
}

/// Length of a namespace prefix `/NS/` at `i` that is followed by an
/// identifier, or 0. A `/` that is not followed by this pattern is division.
fn namespace_len(b: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    if !b.get(j).copied().is_some_and(ident_start) {
        return 0;
    }
    while j < b.len() && ident_char(b[j]) {
        j += 1;
    }
    if b.get(j) == Some(&b'/') && b.get(j + 1).copied().is_some_and(ident_start) {
        j + 1 - i
    } else {
        0
    }
}
