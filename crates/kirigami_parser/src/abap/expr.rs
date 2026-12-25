//! Built-in rules for names, literals, expressions and conditions.
//!
//! Expressions are parsed by hand rather than by the grammar notation: their
//! shape depends on whether tokens are glued (`meth( )` is a call, `f(3)` an
//! offset and length, `itab[ … ]` a table expression) and on the words inside
//! constructor expressions.

use super::SyntaxKind as K;
use super::matcher::{Matcher, is_operator_word};
use abap_syntax::Span;
use abap_syntax::abap::TokenKind as L;

const BINARY_OPS: &[&str] = &[
    "+", "-", "*", "/", "**", "DIV", "MOD", "&&", "&", "BIT-AND", "BIT-OR", "BIT-XOR",
];

pub(crate) const COMPARISON_OPS: &[&str] = &[
    "=", "<>", "><", "<", ">", "<=", ">=", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE", "CO",
    "CN", "CA", "NA", "CS", "NS", "CP", "NP", "BYTE-CO", "BYTE-CN", "BYTE-CA", "BYTE-NA",
    "BYTE-CS", "BYTE-NS", "O", "Z", "M",
];

const CONSTRUCTORS: &[&str] = &[
    "VALUE",
    "NEW",
    "CONV",
    "CORRESPONDING",
    "CAST",
    "REF",
    "EXACT",
    "REDUCE",
    "FILTER",
    "COND",
    "SWITCH",
];

/// Words with a meaning inside constructor expressions.
const CONSTRUCTOR_WORDS: &[&str] = &[
    "BASE",
    "LET",
    "IN",
    "FOR",
    "UNTIL",
    "WHILE",
    "THEN",
    "WHERE",
    "INDEX",
    "INTO",
    "GROUPS",
    "OF",
    "GROUP",
    "BY",
    "ASCENDING",
    "DESCENDING",
    "WITHOUT",
    "MEMBERS",
    "INIT",
    "NEXT",
    "WHEN",
    "ELSE",
    "OTHERS",
    "THROW",
    "RESUMABLE",
    "SHORTDUMP",
    "MAPPING",
    "EXCEPT",
    "DEFAULT",
    "DISCARDING",
    "DUPLICATES",
    "DEEP",
    "APPENDING",
    "USING",
    "KEY",
    "TABLE",
    "OPTIONAL",
    "STEP",
    "REFERENCE",
    "AS",
    "TEXT",
    "SIZE",
    "LINES",
    "CHANGING",
    "CONTROL",
    "MESSAGE",
    "EXACT",
    "FROM",
];

/// Comparison operators written as words: after them `MESSAGE` is a name.
const COMPARISON_WORDS: &[&str] = &[
    "CS", "NS", "CP", "NP", "CO", "CN", "CA", "NA", "EQ", "NE", "LT", "GT", "LE", "GE", "IS", "IN",
    "BETWEEN", "<>", "<", ">", "<=", ">=",
];

/// Words that open a condition inside a constructor expression.
const CONSTRUCTOR_CONDITIONS: &[&str] = &["WHEN", "WHERE", "UNTIL", "WHILE"];

const PARAM_GROUPS: &[&str] = &[
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
];

fn is_assignment_op(w: &str) -> bool {
    matches!(w, "=" | "+=" | "-=" | "*=" | "/=" | "&&=" | "?=")
}

fn one_of(word: &str, list: &[&str]) -> bool {
    list.iter().any(|w| w.eq_ignore_ascii_case(word))
}

fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())
}

fn is_name_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'%' | b'/' | b'>' | b'<' | b'$' | b'*' | b'!')
}

impl Matcher<'_> {
    // ---- names and literals --------------------------------------------

    /// A name: any word that is not made only of operator characters.
    pub fn id(&mut self) -> bool {
        match self.word(0) {
            Some(w) if !is_operator_word(w) => {
                self.bump(K::Ident);
                true
            }
            _ => false,
        }
    }

    pub fn int(&mut self) -> bool {
        match self.word(0) {
            Some(w) if is_number(w) => {
                self.bump(K::Number);
                true
            }
            _ => false,
        }
    }

    /// A literal: `'…'`, `` `…` `` (with an optional text symbol `(001)`), a
    /// number or a string template.
    pub fn literal(&mut self) -> bool {
        let Some(t) = self.peek() else {
            return false;
        };
        match t.kind {
            L::CharLiteral | L::StringLiteral => {
                let m = self.start();
                self.bump(if t.kind == L::CharLiteral {
                    K::CharLiteral
                } else {
                    K::StringLiteral
                });
                // Text symbol: 'Text'(001)
                if self.is_kind(0, L::LParen)
                    && self.glued(0)
                    && self.glued(1)
                    && self.is_kind(2, L::RParen)
                    && self.glued(2)
                {
                    self.bump(K::LParen);
                    self.bump(K::Ident);
                    self.bump(K::RParen);
                }
                self.complete(m, K::Literal);
                true
            }
            L::TemplateFull | L::TemplateHead => self.template(),
            L::Word if is_number(self.text_of(t)) => {
                let m = self.start();
                self.bump(K::Number);
                self.complete(m, K::Literal);
                true
            }
            _ => false,
        }
    }

    fn template(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            if p.is_kind(0, L::TemplateFull) {
                p.bump(K::TemplateFull);
                p.complete(m, K::TemplateExpr);
                return true;
            }
            if !p.is_kind(0, L::TemplateHead) {
                return false;
            }
            p.bump(K::TemplateHead);
            loop {
                let e = p.start();
                if !p.expr() {
                    return false;
                }
                // Formatting options: `{ x WIDTH = 10 ALIGN = LEFT }`.
                while p.word(0).is_some() && p.word(1) == Some("=") {
                    p.bump(K::Keyword);
                    p.bump(K::Operator);
                    if !p.expr() {
                        return false;
                    }
                }
                p.complete(e, K::TemplateEmbed);
                if p.is_kind(0, L::TemplateMiddle) {
                    p.bump(K::TemplateMiddle);
                } else if p.is_kind(0, L::TemplateTail) {
                    p.bump(K::TemplateTail);
                    break;
                } else {
                    return false;
                }
            }
            p.complete(m, K::TemplateExpr);
            true
        })
    }

    /// A type name: `#`, or a word with components and selectors
    /// (`zcl_x=>ty_t`, `struc-comp`, `if_x~ty`).
    pub fn type_name(&mut self) -> bool {
        let Some(w) = self.word(0) else {
            return false;
        };
        let m = self.start();
        if w == "#" {
            self.bump(K::Operator);
        } else if is_operator_word(w) {
            self.abandon(m);
            return false;
        } else {
            self.split_word();
            while self.is_kind(0, L::Selector) && self.glued(0) && self.word(1).is_some() {
                self.bump(K::Selector);
                self.split_word();
            }
        }
        self.complete(m, K::TypeName);
        true
    }

    /// The number of tokens inside a dynamic name at the current position:
    /// `(name)`, `('NAME')`, `( name )` or `(zif_x=>c_name)` (no blanks).
    pub fn dynamic_len(&self) -> Option<usize> {
        if !self.is_kind(0, L::LParen) {
            return None;
        }
        let inner = self.nth(1)?;
        if !matches!(inner.kind, L::Word | L::CharLiteral | L::StringLiteral) {
            return None;
        }
        if self.is_kind(2, L::RParen) {
            return Some(1);
        }
        if !inner.glued {
            return None;
        }
        let mut n = 2;
        while let Some(t) = self.nth(n) {
            if !t.glued || matches!(t.kind, L::LParen | L::Comma | L::Period) {
                return None;
            }
            if t.kind == L::RParen {
                return Some(n - 1);
            }
            n += 1;
        }
        None
    }

    /// A dynamic name: `(name)`, `('NAME')`, `( name )`, `(zif_x=>c_name)`.
    pub fn dynamic(&mut self) -> bool {
        let Some(n) = self.dynamic_len() else {
            return false;
        };
        let m = self.start();
        self.bump(K::LParen);
        for _ in 0..n {
            if self.is_kind(0, L::Word) {
                self.split_word();
            } else {
                self.bump_plain();
            }
        }
        self.bump(K::RParen);
        self.complete(m, K::Dynamic);
        true
    }

    /// A list position for `WRITE`, `ULINE` and similar statements: `/`,
    /// `/10`, `10`, `pos`, `/pos`, each with an optional length `(20)`.
    pub fn position(&mut self) -> bool {
        let Some(w) = self.word(0) else {
            return false;
        };
        let rest = w.strip_prefix('/').unwrap_or(w);
        let simple = rest.is_empty() || is_number(rest);
        if !simple && !(self.is_kind(1, L::LParen) && self.glued(1)) {
            return false;
        }
        let m = self.start();
        if simple {
            self.bump(if rest.is_empty() {
                K::Operator
            } else {
                K::Number
            });
        } else {
            self.split_word();
        }
        if self.is_kind(0, L::LParen) && self.glued(0) && self.glued(1) {
            self.bump(K::LParen);
            while !self.at_end() && !self.is_kind(0, L::RParen) {
                self.bump_plain();
            }
            if !self.is_kind(0, L::RParen) {
                return false;
            }
            self.bump(K::RParen);
        }
        self.complete(m, K::OffsetLength);
        true
    }

    /// Emits the current word split into names and component selectors:
    /// `ls_a-b` becomes `ls_a`, `-`, `b`; `x+5` becomes `x`, `+`, `5`.
    pub fn split_word(&mut self) {
        self.split_word_from(0);
    }

    /// Like [`Self::split_word`], for the word without its first byte.
    pub fn split_word_tail(&mut self) {
        self.split_word_from(1);
    }

    /// Like [`Self::split_word`], for the part of the word from byte `from`.
    fn split_word_from(&mut self, from: usize) {
        let Some(t) = self.peek() else {
            return;
        };
        let text = &self.text_of(t)[from..];
        let b = text.as_bytes();
        let base = t.span.start + from as u32;
        let mut start = 0usize;
        let mut i = 1usize;
        while i < b.len() {
            let sep = b[i];
            let splits = (sep == b'-' || sep == b'+')
                && is_name_char(b[i - 1])
                && b.get(i + 1).is_some_and(|&c| is_name_char(c) && c != b'>');
            if splits && b[i - 1] != b'<' {
                self.piece(&text[start..i], base + start as u32);
                let kind = if sep == b'-' { K::Dash } else { K::Operator };
                self.token(kind, Span::new(base + i as u32, base + i as u32 + 1));
                start = i + 1;
            }
            i += 1;
        }
        self.piece(&text[start..], base + start as u32);
        self.pos += 1;
        self.furthest = self.furthest.max(self.pos);
    }

    fn piece(&mut self, text: &str, at: u32) {
        let kind = if is_number(text) {
            K::Number
        } else if is_operator_word(text) {
            K::Operator
        } else {
            K::Ident
        };
        self.token(kind, Span::new(at, at + text.len() as u32));
    }

    // ---- operands ------------------------------------------------------

    pub fn operand(&mut self) -> bool {
        self.nested(|p| p.operand_inner())
    }

    fn operand_inner(&mut self) -> bool {
        let Some(t) = self.peek() else {
            return false;
        };
        match t.kind {
            L::CharLiteral | L::StringLiteral | L::TemplateFull | L::TemplateHead => self.literal(),
            L::LParen if self.glued(1) && self.dynamic_len().is_some() => {
                // Dynamic name with selectors: `('CL_X')=>('METH')`.
                let m = self.start();
                if !self.dynamic() || self.postfix().is_none() {
                    return false;
                }
                self.complete(m, K::PathExpr);
                true
            }
            L::LParen => {
                let m = self.start();
                self.bump(K::LParen);
                if !self.expr() || !self.is_kind(0, L::RParen) {
                    return false;
                }
                self.bump(K::RParen);
                self.complete(m, K::ParenExpr);
                true
            }
            L::Word => {
                let w = self.text_of(t);
                if is_number(w) {
                    let m = self.start();
                    self.bump(K::Number);
                    self.complete(m, K::Literal);
                    return true;
                }
                if is_operator_word(w) {
                    return false;
                }
                if self.at_inline_declaration() {
                    return self.inline_declaration();
                }
                let m = self.start();
                if self.at_constructor() {
                    if !self.constructor() {
                        return false;
                    }
                    return match self.postfix() {
                        Some(true) => {
                            self.complete(m, K::PathExpr);
                            true
                        }
                        Some(false) => {
                            self.abandon(m);
                            true
                        }
                        None => false,
                    };
                }
                self.split_word();
                if self.postfix().is_none() {
                    return false;
                }
                self.complete(m, K::PathExpr);
                true
            }
            _ => false,
        }
    }

    /// Selectors, calls, offsets and table expressions after an operand.
    /// Returns whether anything was consumed, or `None` on a syntax error.
    fn postfix(&mut self) -> Option<bool> {
        let mut any = false;
        while let Some(t) = self.peek() {
            match t.kind {
                L::Selector if t.glued => {
                    self.bump(K::Selector);
                    match self.word(0) {
                        Some("*") => self.bump(K::Operator),
                        Some(_) => self.split_word(),
                        None if self.is_kind(0, L::LParen) => {
                            if !self.dynamic() {
                                return None;
                            }
                        }
                        None => return None,
                    }
                }
                L::LParen if t.glued => {
                    let next_glued = self.glued(1) && !self.is_kind(1, L::RParen);
                    if next_glued {
                        // Offset and length: `f(3)`, `f+2(*)`.
                        let m = self.start();
                        self.bump(K::LParen);
                        while !self.at_end() && !self.is_kind(0, L::RParen) {
                            self.bump_plain();
                        }
                        if !self.is_kind(0, L::RParen) {
                            return None;
                        }
                        self.bump(K::RParen);
                        self.complete(m, K::OffsetLength);
                    } else if !self.call_args() {
                        return None;
                    }
                }
                L::LBracket if t.glued => {
                    if !self.table_expression() {
                        return None;
                    }
                }
                // Dynamic selectors: `(name)=>(meth)`, `ref->(attr)`,
                // `itab[ 1 ]-(comp)`.
                L::Word
                    if t.glued
                        && matches!(self.text_of(t), "=>" | "->" | "-")
                        && self.is_kind(1, L::LParen)
                        && self.glued(1) =>
                {
                    let kind = if self.text_of(t) == "-" {
                        K::Dash
                    } else {
                        K::Selector
                    };
                    self.bump(kind);
                    if !self.dynamic() {
                        return None;
                    }
                }
                // Next association of a mesh path: `…[ … ]\_assoc[ … ]`.
                L::Word
                    if t.glued
                        && (self.text_of(t).starts_with('\\')
                            || (self.text_of(t).starts_with('_')
                                && self.is_kind(1, L::LBracket)
                                && self.glued(1))) =>
                {
                    self.bump(K::Ident);
                }
                // A component after a call or table expression:
                // `meth( )-comp`, `itab[ 1 ]-comp`.
                L::Word
                    if t.glued && self.text_of(t).starts_with('-') && self.text_of(t).len() > 1 =>
                {
                    self.token(
                        K::Dash,
                        abap_syntax::Span::new(t.span.start, t.span.start + 1),
                    );
                    self.split_word_from(1);
                }
                _ => break,
            }
            any = true;
        }
        Some(any)
    }

    fn at_constructor(&self) -> bool {
        self.word(0).is_some_and(|w| one_of(w, CONSTRUCTORS)) && self.word(1).is_some() && {
            // The type may have selectors: `VALUE zcl=>ty( … )`.
            let mut n = 2;
            while self.is_kind(n, L::Selector) && self.word(n + 1).is_some() {
                n += 2;
            }
            self.is_kind(n, L::LParen) && self.glued(n)
        }
    }

    fn constructor(&mut self) -> bool {
        let m = self.start();
        self.bump(K::Keyword);
        if !self.type_name() || !self.is_kind(0, L::LParen) {
            return false;
        }
        self.bump(K::LParen);
        if !self.constructor_body() || !self.is_kind(0, L::RParen) {
            return false;
        }
        self.bump(K::RParen);
        self.complete(m, K::ConstructorExpr);
        true
    }

    /// The items of a constructor expression or of one of its rows, up to
    /// the closing parenthesis.
    fn constructor_body(&mut self) -> bool {
        self.nested(|p| {
            let mut condition = false;
            // the word before: after BASE and FOR (but FOR GROUPS) comes an operand
            let mut operand_next = false;
            let mut first = true;
            loop {
                let Some(t) = p.peek() else {
                    return false;
                };
                if t.kind == L::RParen {
                    return true;
                }
                let at_first = std::mem::replace(&mut first, false);
                let after_operand_word = std::mem::replace(&mut operand_next, false);
                if condition {
                    condition = false;
                    if !p.cond() {
                        return false;
                    }
                    continue;
                }
                if t.kind == L::LParen {
                    // A row `( a = 1 )`, unless the parenthesis is part of an
                    // arithmetic expression: `( a - b ) / 60`.
                    let before = p.mark();
                    let m = p.start();
                    p.bump(K::LParen);
                    if p.constructor_body() && p.is_kind(0, L::RParen) {
                        p.bump(K::RParen);
                        let arithmetic = p.word(0).is_some_and(|w| one_of(w, BINARY_OPS));
                        if !arithmetic {
                            p.complete(m, K::RowExpr);
                            continue;
                        }
                    }
                    p.restore(before);
                    if !p.expr() {
                        return false;
                    }
                    continue;
                }
                let word = p.word(0);
                if word == Some("*") {
                    p.bump(K::Operator);
                    continue;
                }
                if word.is_some_and(|w| !is_operator_word(w))
                    && p.word(1).is_some_and(is_assignment_op)
                {
                    let m = p.start();
                    if !p.target() {
                        return false;
                    }
                    p.bump(K::Operator);
                    if !p.expr() {
                        return false;
                    }
                    p.complete(m, K::NamedArg);
                    continue;
                }
                // `CORRESPONDING #( b MAPPING FROM ENTITY USING CONTROL )`
                if p.is_word(0, "MAPPING")
                    && (p.is_word(1, "FROM") || p.is_word(1, "TO"))
                    && p.is_word(2, "ENTITY")
                {
                    for _ in 0..3 {
                        p.bump(K::Keyword);
                    }
                    if p.is_word(0, "USING") && p.is_word(1, "CONTROL") {
                        p.bump(K::Keyword);
                        p.bump(K::Keyword);
                    }
                    continue;
                }
                if let Some(w) = word
                    && one_of(w, CONSTRUCTOR_WORDS)
                    && !p.at_constructor()
                    && !p.constructor_word_is_operand(after_operand_word, at_first)
                {
                    condition = one_of(w, CONSTRUCTOR_CONDITIONS);
                    operand_next = w.eq_ignore_ascii_case("BASE")
                        || (w.eq_ignore_ascii_case("FOR") && !p.is_word(1, "GROUPS"));
                    p.bump(K::Keyword);
                    continue;
                }
                if !p.expr() {
                    return false;
                }
            }
        })
    }

    /// Whether a word of [`CONSTRUCTOR_WORDS`] at the cursor is a name:
    /// right after `BASE` or `FOR`, called (`lines( t )`), with a component
    /// (`key-a`), or alone in a row (`( message )`).
    fn constructor_word_is_operand(&self, after_operand_word: bool, at_first: bool) -> bool {
        if after_operand_word {
            return true;
        }
        let next = self.nth(1).filter(|t| t.glued).map(|t| self.text_of(t));
        if self.is_kind(1, L::LParen) && self.glued(1) {
            return true;
        }
        if next.is_some_and(|n| matches!(n, "-" | "->" | "=>")) {
            return true;
        }
        at_first && self.is_kind(1, L::RParen)
    }

    /// The argument list of a method call, from `(` to `)`.
    fn call_args(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            p.bump(K::LParen);
            if !p.is_kind(0, L::RParen) {
                // `THROW zcx( MESSAGE e001(zz) WITH a param = 1 )` and
                // `THROW zcx( USING MESSAGE )`.
                if p.is_word(0, "USING") && p.is_word(1, "MESSAGE") {
                    p.bump(K::Keyword);
                    p.bump(K::Keyword);
                } else if p.is_word(0, "MESSAGE")
                    && !p.is_kind(1, L::RParen)
                    && p.word(1) != Some("=")
                    && !p.word(1).is_some_and(|w| one_of(w, COMPARISON_WORDS))
                {
                    let before = p.mark();
                    p.bump(K::Keyword);
                    let mut ok = p.rule("message_spec");
                    if ok && p.is_word(0, "WITH") {
                        p.bump(K::Keyword);
                        while ok && !p.at_named_arg() && !p.is_kind(0, L::RParen) {
                            ok = p.expr();
                        }
                    }
                    if !ok {
                        p.restore(before);
                    }
                }
                let ok = if p.is_kind(0, L::RParen) {
                    true
                } else if p.word(0).is_some_and(|w| one_of(w, PARAM_GROUPS)) {
                    p.param_groups()
                } else if p.at_named_arg() {
                    let before = p.mark();
                    let named = p.named_args() && p.is_kind(0, L::RParen);
                    if !named {
                        p.restore(before);
                    }
                    named || p.cond()
                } else {
                    p.cond()
                };
                if !ok {
                    return false;
                }
            }
            if !p.is_kind(0, L::RParen) {
                return false;
            }
            p.bump(K::RParen);
            p.complete(m, K::ArgList);
            true
        })
    }

    fn at_named_arg(&self) -> bool {
        // a parameter name, not a number or literal (`xsdbool( 0 = a )`)
        self.word(0).is_some_and(|w| {
            !is_operator_word(w)
                && !w.starts_with(|c: char| c.is_ascii_digit() || c == '\'' || c == '`')
        }) && self.word(1) == Some("=")
    }

    fn named_args(&mut self) -> bool {
        let mut any = false;
        while self.at_named_arg() {
            let m = self.start();
            // `boolx( bool = log_exp bit = n )` takes a logical expression.
            let logical = self.is_word(0, "BOOL");
            self.bump(K::Ident);
            self.bump(K::Operator);
            let before = self.mark();
            let ok = (logical && self.cond()) || {
                self.restore(before);
                self.expr()
            };
            if !ok {
                return false;
            }
            self.complete(m, K::NamedArg);
            any = true;
        }
        any
    }

    /// Parameter groups: `EXPORTING a = 1 IMPORTING b = c EXCEPTIONS x = 1`.
    pub fn param_groups(&mut self) -> bool {
        let mut any = false;
        while let Some(w) = self.word(0) {
            if !one_of(w, PARAM_GROUPS) {
                break;
            }
            let m = self.start();
            self.bump(K::Keyword);
            if !self.named_args() {
                return false;
            }
            self.complete(m, K::ParamGroup);
            any = true;
        }
        any
    }

    fn table_expression(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            p.bump(K::LBracket);
            loop {
                let Some(t) = p.peek() else {
                    return false;
                };
                if t.kind == L::RBracket {
                    break;
                }
                let word = p.word(0);
                if let Some(n) = p.dynamic_len()
                    && p.word(n + 2) == Some("=")
                {
                    let k = p.start();
                    p.dynamic();
                    p.bump(K::Operator);
                    if !p.expr() {
                        return false;
                    }
                    p.complete(k, K::NamedArg);
                    continue;
                }
                if p.at_named_arg() || (word.is_some() && p.word(1) == Some("=")) {
                    let n = p.start();
                    if !p.operand() {
                        return false;
                    }
                    p.bump(K::Operator);
                    if !p.expr() {
                        return false;
                    }
                    p.complete(n, K::NamedArg);
                } else if word.is_some_and(|w| w.eq_ignore_ascii_case("WHERE")) {
                    // Mesh path: `mesh-assoc[ source WHERE cond ]`.
                    p.bump(K::Keyword);
                    if !p.cond() {
                        return false;
                    }
                } else if word.is_some_and(|w| one_of(w, &["KEY", "COMPONENTS", "INDEX", "TABLE"]))
                    && !p.is_kind(1, L::RBracket)
                {
                    p.bump(K::Keyword);
                    if p.word(0).is_some()
                        && p.word(1)
                            .is_some_and(|w| one_of(w, &["COMPONENTS", "INDEX"]))
                    {
                        p.bump(K::Ident);
                    }
                } else if !p.expr() {
                    return false;
                }
            }
            p.bump(K::RBracket);
            p.complete(m, K::TableExpr);
            true
        })
    }

    fn at_inline_declaration(&self) -> bool {
        self.word(0)
            .is_some_and(|w| one_of(w, &["DATA", "FINAL", "FIELD-SYMBOL"]))
            && self.is_kind(1, L::LParen)
            && self.glued(1)
            && self.word(2).is_some()
            && self.is_kind(3, L::RParen)
    }

    fn inline_declaration(&mut self) -> bool {
        let m = self.start();
        self.bump(K::Keyword);
        self.bump(K::LParen);
        self.bump(K::Ident);
        self.bump(K::RParen);
        self.complete(m, K::InlineDecl);
        true
    }

    /// A writable operand or an inline declaration.
    pub fn target(&mut self) -> bool {
        if self.at_inline_declaration() {
            return self.inline_declaration();
        }
        self.operand()
    }

    // ---- expressions ---------------------------------------------------

    pub fn expr(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            if !p.unary_operand() {
                return false;
            }
            let mut binary = false;
            while let Some(w) = p.word(0) {
                if !one_of(w, BINARY_OPS) || p.nth(1).is_none() {
                    break;
                }
                let before = p.mark();
                let kind = if is_operator_word(w) {
                    K::Operator
                } else {
                    K::Keyword
                };
                p.bump(kind);
                if !p.unary_operand() {
                    p.restore(before);
                    break;
                }
                binary = true;
            }
            if binary {
                p.complete(m, K::BinaryExpr);
            } else {
                p.abandon(m);
            }
            true
        })
    }

    fn unary_operand(&mut self) -> bool {
        match self.word(0) {
            Some("-" | "+") if self.nth(1).is_some() => {
                let m = self.start();
                self.bump(K::Operator);
                if !self.unary_operand() {
                    return false;
                }
                self.complete(m, K::UnaryExpr);
                true
            }
            Some(w) if w.eq_ignore_ascii_case("BIT-NOT") && self.nth(1).is_some() => {
                let m = self.start();
                self.bump(K::Keyword);
                if !self.unary_operand() {
                    return false;
                }
                self.complete(m, K::UnaryExpr);
                true
            }
            _ => self.operand(),
        }
    }

    // ---- conditions ----------------------------------------------------

    pub fn cond(&mut self) -> bool {
        self.nested(|p| p.logical(&["OR", "EQUIV"], |p| p.logical(&["AND"], |p| p.not_cond())))
    }

    pub(super) fn logical(&mut self, ops: &[&str], next: impl Fn(&mut Self) -> bool) -> bool {
        let m = self.start();
        if !next(self) {
            return false;
        }
        let mut n = 0;
        while self.word(0).is_some_and(|w| one_of(w, ops)) && self.nth(1).is_some() {
            self.bump(K::Keyword);
            if !next(self) {
                return false;
            }
            n += 1;
        }
        if n > 0 {
            self.complete(m, K::LogicalExpr);
        } else {
            self.abandon(m);
        }
        true
    }

    fn not_cond(&mut self) -> bool {
        self.nested(|p| {
            if p.is_word(0, "NOT") && p.nth(1).is_some() {
                let m = p.start();
                p.bump(K::Keyword);
                if !p.not_cond() {
                    return false;
                }
                p.complete(m, K::NotExpr);
                return true;
            }
            let key = (p.pos, p.depth());
            if let Some(&reached) = p.failed_paren_conds.get(&key) {
                p.furthest = p.furthest.max(reached);
            } else if p.is_kind(0, L::LParen) {
                let before = p.mark();
                let outer = std::mem::replace(&mut p.furthest, 0);
                if p.paren_cond() {
                    p.furthest = p.furthest.max(outer);
                    return true;
                }
                let reached = p.furthest;
                p.furthest = reached.max(outer);
                p.restore(before);
                p.failed_paren_conds.insert(key, reached);
            }
            p.comparison()
        })
    }

    /// A condition in brackets that is not the start of an operand, such
    /// as `( a = b ) + 1`.
    fn paren_cond(&mut self) -> bool {
        let m = self.start();
        self.bump(K::LParen);
        if self.cond() && self.is_kind(0, L::RParen) {
            self.bump(K::RParen);
            let continues = self
                .word(0)
                .is_some_and(|w| one_of(w, BINARY_OPS) || one_of(w, COMPARISON_OPS))
                || self.is_word(0, "IS")
                || self.is_word(0, "BETWEEN")
                || self.is_word(0, "IN");
            if !continues {
                self.complete(m, K::ParenExpr);
                return true;
            }
        }
        false
    }

    fn comparison(&mut self) -> bool {
        let m = self.start();
        if !self.expr() {
            return false;
        }
        let Some(w) = self.word(0) else {
            self.abandon(m);
            return true;
        };
        let negated = w.eq_ignore_ascii_case("NOT");
        let w2 = if negated { self.word(1) } else { Some(w) };
        if !negated && one_of(w, COMPARISON_OPS) && self.nth(1).is_some() {
            self.bump(if is_operator_word(w) {
                K::Operator
            } else {
                K::Keyword
            });
            if !self.expr() {
                return false;
            }
        } else if !negated && w.eq_ignore_ascii_case("IS") {
            self.bump(K::Keyword);
            if self.is_word(0, "NOT") {
                self.bump(K::Keyword);
            }
            match self.word(0).map(str::to_ascii_uppercase).as_deref() {
                Some("INITIAL" | "BOUND" | "ASSIGNED" | "SUPPLIED" | "REQUESTED") => {
                    self.bump(K::Keyword)
                }
                Some("INSTANCE") if self.is_word(1, "OF") => {
                    self.bump(K::Keyword);
                    self.bump(K::Keyword);
                    if !self.type_name() {
                        return false;
                    }
                }
                _ => return false,
            }
        } else if w2.is_some_and(|w| w.eq_ignore_ascii_case("BETWEEN")) {
            if negated {
                self.bump(K::Keyword);
            }
            self.bump(K::Keyword);
            if !self.expr() || !self.is_word(0, "AND") {
                return false;
            }
            self.bump(K::Keyword);
            if !self.expr() {
                return false;
            }
        } else if w2.is_some_and(|w| w.eq_ignore_ascii_case("IN"))
            && self.nth(usize::from(negated) + 1).is_some()
        {
            if negated {
                self.bump(K::Keyword);
            }
            self.bump(K::Keyword);
            if !self.expr() {
                return false;
            }
        } else {
            self.abandon(m);
            return true;
        }
        self.complete(m, K::ComparisonExpr);
        true
    }
}
