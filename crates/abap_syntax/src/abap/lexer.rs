//! Lossless, error-tolerant ABAP lexer.
//!
//! Every byte of the input ends up in exactly one token. ABAP requires
//! whitespace around arithmetic and comparison operators, so the lexer splits
//! only at whitespace, at the characters `. , : ( ) [ ] { } ' ` | "`, at the
//! selectors `->`, `=>` and `~` when they stand between two non-blank
//! characters, and after a leading `@`. Everything else is one word.

use super::verbatim::{self, RegionKind};
use super::{Lexed, Token, TokenKind};
use crate::source::SourceText;
use crate::span::Span;
use crate::token::{LexError, LexErrorKind, TokenKind as _};

/// Lexes an ABAP source. Never fails; problems are in [`Lexed::errors`].
///
/// [`Lexed::errors`]: crate::token::Lexed::errors
pub fn lex(src: &SourceText) -> Lexed {
    let text = src.text();
    let mut lx = Lexer {
        text,
        b: text.as_bytes(),
        i: 0,
        out: Lexed {
            tokens: Vec::with_capacity(text.len() / 4),
            errors: Vec::new(),
        },
        gap: true,
        stmt_start: 0,
        templates: Vec::new(),
    };
    lx.run();
    lx.out
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    i: usize,
    out: Lexed,
    /// True when the previous token is trivia (or there is none).
    gap: bool,
    /// Index of the first token of the current statement.
    stmt_start: usize,
    /// One entry per open template expression: depth of `{` inside it, and
    /// the offset of the template's start for error reporting.
    templates: Vec<(u32, usize)>,
}

fn is_delimiter(c: u8) -> bool {
    matches!(
        c,
        b' ' | b'\t'
            | b'\r'
            | b'\n'
            | b'.'
            | b','
            | b':'
            | b'('
            | b')'
            | b'['
            | b']'
            | b'{'
            | b'}'
            | b'\''
            | b'`'
            | b'|'
            | b'"'
    )
}

fn is_blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r')
}

impl Lexer<'_> {
    fn at(&self, k: usize) -> u8 {
        self.b.get(k).copied().unwrap_or(0)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.b[self.i..].starts_with(s.as_bytes())
    }

    fn push(&mut self, kind: TokenKind, end: usize) {
        debug_assert!(end > self.i && self.text.is_char_boundary(end));
        self.out.tokens.push(Token {
            kind,
            span: Span::new(self.i as u32, end as u32),
        });
        self.i = end;
        self.gap = kind.is_trivia();
    }

    fn error(&mut self, kind: LexErrorKind, at: usize) {
        let mut end = (at + 1).min(self.b.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        self.out.errors.push(LexError {
            kind,
            span: Span::new(at as u32, end as u32),
        });
    }

    fn run(&mut self) {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            let col0 = self.i == 0 || self.b[self.i - 1] == b'\n';
            match c {
                b'\n' => self.push(TokenKind::Newline, self.i + 1),
                b' ' | b'\t' | b'\r' => {
                    let mut j = self.i;
                    while is_blank(self.at(j)) {
                        j += 1;
                    }
                    self.push(TokenKind::Whitespace, j);
                }
                b'*' if col0 => {
                    let end = self.line_end(self.i);
                    self.push(TokenKind::StarComment, end);
                }
                b'"' => {
                    let end = self.line_end(self.i);
                    let kind = if self.starts_with("\"!") {
                        TokenKind::DocComment
                    } else if self.starts_with("\"#EC") {
                        TokenKind::PseudoComment
                    } else {
                        TokenKind::QuoteComment
                    };
                    self.push(kind, end);
                }
                b'\'' | b'`' => {
                    let end = self.quoted(c);
                    let kind = if c == b'\'' {
                        TokenKind::CharLiteral
                    } else {
                        TokenKind::StringLiteral
                    };
                    self.push(kind, end);
                }
                b'|' => self.template(true),
                b'}' if self.templates.last().is_some_and(|t| t.0 == 0) => {
                    self.templates.pop();
                    self.template(false);
                }
                b'{' => {
                    if let Some(t) = self.templates.last_mut() {
                        t.0 += 1;
                    }
                    self.push(TokenKind::LBrace, self.i + 1);
                }
                b'}' => {
                    if let Some(t) = self.templates.last_mut() {
                        t.0 -= 1;
                    }
                    self.push(TokenKind::RBrace, self.i + 1);
                }
                b'.' => {
                    self.push(TokenKind::Period, self.i + 1);
                    self.after_period();
                }
                b',' => self.push(TokenKind::Comma, self.i + 1),
                b':' => self.push(TokenKind::Colon, self.i + 1),
                b'(' => self.push(TokenKind::LParen, self.i + 1),
                b')' => self.push(TokenKind::RParen, self.i + 1),
                b'[' => self.push(TokenKind::LBracket, self.i + 1),
                b']' => self.push(TokenKind::RBracket, self.i + 1),
                b'@' if !is_delimiter(self.at(self.i + 1)) => self.push(TokenKind::At, self.i + 1),
                _ if self.starts_with("##") => {
                    let end = self.pragma_end();
                    self.push(TokenKind::Pragma, end);
                }
                _ if !self.gap && self.selector_len(self.i) > 0 => {
                    let n = self.selector_len(self.i);
                    self.push(TokenKind::Selector, self.i + n);
                }
                _ => {
                    let mut j = self.i + 1;
                    while j < self.b.len() && !is_delimiter(self.b[j]) && self.selector_len(j) == 0
                    {
                        j += 1;
                    }
                    // Keep multi-byte characters whole.
                    while !self.text.is_char_boundary(j) {
                        j += 1;
                    }
                    self.push(TokenKind::Word, j);
                }
            }
        }
        if let Some(&(_, start)) = self.templates.first() {
            self.error(LexErrorKind::UnterminatedTemplate, start);
        }
    }

    /// End of a pragma `##NAME[p1][p2]` starting at `self.i`. An unclosed `[`
    /// (blank or line end first) is not part of the pragma.
    fn pragma_end(&self) -> usize {
        let mut j = self.i + 2;
        while self.at(j).is_ascii_alphanumeric() || self.at(j) == b'_' {
            j += 1;
        }
        while self.at(j) == b'[' {
            let mut k = j + 1;
            while k < self.b.len() && !matches!(self.b[k], b']' | b' ' | b'\t' | b'\r' | b'\n') {
                k += 1;
            }
            if self.at(k) != b']' {
                break;
            }
            j = k + 1;
        }
        j
    }

    /// Length of a selector (`->`, `=>`, `~`) at `k` that stands between two
    /// non-blank characters (for example `obj->m`, `meth( )->m`), or 0.
    fn selector_len(&self, k: usize) -> usize {
        if k == 0 || matches!(self.at(k - 1), b' ' | b'\t' | b'\r' | b'\n') {
            return 0;
        }
        let n = match (self.at(k), self.at(k + 1)) {
            (b'-', b'>') | (b'=', b'>') => 2,
            (b'~', _) => 1,
            _ => return 0,
        };
        let next = self.at(k + n);
        if next == 0 || is_delimiter(next) {
            0
        } else {
            n
        }
    }

    /// End of a line comment: the line end, without trailing blanks (they are
    /// whitespace).
    fn line_end(&self, from: usize) -> usize {
        let mut end = self.newline_from(from);
        while end > from + 1 && is_blank(self.b[end - 1]) {
            end -= 1;
        }
        end
    }

    /// Offset of the next LF at or after `from`, or the end of the text.
    fn newline_from(&self, from: usize) -> usize {
        self.b[from..]
            .iter()
            .position(|&c| c == b'\n')
            .map_or(self.b.len(), |p| from + p)
    }

    /// End of a `'…'` or `` `…` `` literal; a doubled delimiter is an escape.
    /// An unterminated literal ends at the line end (without trailing blanks).
    fn quoted(&mut self, q: u8) -> usize {
        let mut j = self.i + 1;
        loop {
            match self.at(j) {
                b'\n' => break,
                0 if j >= self.b.len() => break,
                c if c == q => {
                    if self.at(j + 1) == q {
                        j += 2;
                    } else {
                        return j + 1;
                    }
                }
                _ => j += 1,
            }
        }
        self.error(LexErrorKind::UnterminatedLiteral, self.i);
        self.line_end(self.i)
    }

    /// Lexes one literal part of a string template, starting at `|` (start) or
    /// at the `}` that ends an embedded expression. Without a closing `|` or
    /// `{`, the part ends at the line end and the template counts as closed.
    fn template(&mut self, start: bool) {
        let mut j = self.i + 1;
        loop {
            match self.at(j) {
                _ if j >= self.b.len() => break,
                b'\\' => j += 2,
                b'|' => {
                    let kind = if start {
                        TokenKind::TemplateFull
                    } else {
                        TokenKind::TemplateTail
                    };
                    self.push(kind, j + 1);
                    return;
                }
                b'{' => {
                    let kind = if start {
                        TokenKind::TemplateHead
                    } else {
                        TokenKind::TemplateMiddle
                    };
                    let from = self.i;
                    self.push(kind, j + 1);
                    self.templates.push((0, from));
                    return;
                }
                _ => j += 1,
            }
        }
        // Recovery: report the outermost open template once, close all.
        let at = self.templates.first().map_or(self.i, |t| t.1);
        self.templates.clear();
        self.error(LexErrorKind::UnterminatedTemplate, at);
        let end = self.line_end(self.i).max(self.i + 1);
        let mut end = end.min(self.b.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        let kind = if start {
            TokenKind::TemplateFull
        } else {
            TokenKind::TemplateTail
        };
        self.push(kind, end);
    }

    /// After a period: start a new statement, and emit an opaque body if the
    /// finished statement opens an AMDP method, `EXEC SQL` or a macro.
    fn after_period(&mut self) {
        let mut words = [""; 8];
        let mut n = 0;
        let opener_at = self.out.tokens[self.stmt_start..]
            .iter()
            .find(|t| !t.kind.is_trivia())
            .map_or(self.i - 1, |t| t.span.start as usize);
        for t in &self.out.tokens[self.stmt_start..] {
            if t.kind == TokenKind::Word {
                words[n] = t.span.text(self.text);
                n += 1;
                if n == words.len() {
                    break;
                }
            }
        }
        self.stmt_start = self.out.tokens.len();
        if !self.templates.is_empty() {
            return;
        }
        let Some(kind) = RegionKind::of_statement(&words[..n]) else {
            return;
        };
        match verbatim::scan_body(self.text, self.i, kind) {
            Some(end) if end > self.i => {
                self.push(TokenKind::Opaque, end);
                self.stmt_start = self.out.tokens.len();
            }
            Some(_) => {}
            None => self.error(
                LexErrorKind::MissingBlockEnd {
                    closer: kind.closer(),
                },
                opener_at,
            ),
        }
    }
}
