//! The recursive-descent parser for the CDS family.

use super::SyntaxKind as K;
use crate::SyntaxError;
use crate::event::{Event, TOMBSTONE};
use abap_syntax::Span;
use abap_syntax::cds::{Dialect, TokenKind as L};

/// Deepest nesting of expressions, blocks and groups before the parser
/// gives up on structure, so that hostile input cannot overflow the stack.
const MAX_DEPTH: u32 = 200;

#[derive(Debug, Clone, Copy)]
pub(super) struct Tok {
    pub kind: L,
    pub span: Span,
    /// No trivia between this token and the one before it.
    pub glued: bool,
}

/// An open node: the index of its start event.
#[derive(Debug, Clone, Copy)]
struct Marker(usize);

pub(super) struct Parser<'a> {
    text: &'a str,
    toks: &'a [Tok],
    dialect: Dialect,
    pos: usize,
    depth: u32,
    pub events: Vec<Event>,
    pub errors: Vec<SyntaxError>,
}

/// Words that end an expression in a select list or header even where an
/// identifier could follow.
const CLAUSE_WORDS: &[&str] = &[
    "as",
    "where",
    "group",
    "having",
    "union",
    "except",
    "intersect",
    "association",
    "composition",
    "join",
    "inner",
    "left",
    "right",
    "cross",
    "on",
    "with",
    "then",
    "when",
    "else",
    "end",
    "and",
    "or",
    "not",
    "is",
    "between",
    "like",
    "escape",
    "preserving",
    "from",
    "implemented",
    "returns",
    "provider",
    "order",
    "ascending",
    "descending",
];

const JOIN_WORDS: &[&str] = &["inner", "left", "right", "cross", "full", "outer", "join"];

impl<'a> Parser<'a> {
    pub fn new(text: &'a str, toks: &'a [Tok], dialect: Dialect) -> Parser<'a> {
        Parser {
            text,
            toks,
            dialect,
            pos: 0,
            depth: 0,
            events: Vec::with_capacity(toks.len() * 2),
            errors: Vec::new(),
        }
    }

    // ---- token access -------------------------------------------------

    fn nth(&self, n: usize) -> Option<Tok> {
        self.toks.get(self.pos + n).copied()
    }

    fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }

    fn kind(&self, n: usize) -> Option<L> {
        self.nth(n).map(|t| t.kind)
    }

    fn is(&self, n: usize, kind: L) -> bool {
        self.kind(n) == Some(kind)
    }

    fn text_of(&self, t: Tok) -> &'a str {
        &self.text[t.span.start as usize..t.span.end as usize]
    }

    /// The identifier at `n`, if there is one.
    fn word(&self, n: usize) -> Option<&'a str> {
        let t = self.nth(n)?;
        (t.kind == L::Ident).then(|| self.text_of(t))
    }

    fn is_word(&self, n: usize, w: &str) -> bool {
        self.word(n).is_some_and(|x| x.eq_ignore_ascii_case(w))
    }

    fn is_any_word(&self, n: usize, ws: &[&str]) -> bool {
        self.word(n)
            .is_some_and(|x| ws.iter().any(|w| x.eq_ignore_ascii_case(w)))
    }

    fn is_punct(&self, n: usize, c: &str) -> bool {
        self.nth(n)
            .is_some_and(|t| t.kind == L::Punct && self.text_of(t) == c)
    }

    fn glued(&self, n: usize) -> bool {
        self.nth(n).is_some_and(|t| t.glued)
    }

    // ---- events ---------------------------------------------------------

    fn start(&mut self) -> Marker {
        self.events.push(Event::Start(TOMBSTONE));
        Marker(self.events.len() - 1)
    }

    fn complete(&mut self, m: Marker, kind: K) {
        self.events[m.0] = Event::Start(kind as u16);
        self.events.push(Event::Finish);
    }

    /// Wraps everything since `m` (which must be a position in the event
    /// list, as returned by [`Parser::here`]) into a new node.
    fn wrap(&mut self, at: usize, kind: K) {
        self.events.insert(at, Event::Start(kind as u16));
        self.events.push(Event::Finish);
    }

    fn here(&self) -> usize {
        self.events.len()
    }

    fn bump_as(&mut self, kind: K) {
        if let Some(t) = self.nth(0) {
            self.events.push(Event::Token {
                kind: kind as u16,
                span: t.span,
            });
            self.pos += 1;
        }
    }

    /// Emits the current token with the kind the lexer gave it.
    fn bump(&mut self) {
        if let Some(t) = self.nth(0) {
            self.events.push(Event::Token {
                kind: t.kind as u16,
                span: t.span,
            });
            self.pos += 1;
        }
    }

    fn keyword(&mut self) {
        self.bump_as(K::Keyword);
    }

    /// Bumps the word `w` as a keyword if it is next.
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(0, w) {
            self.keyword();
            true
        } else {
            false
        }
    }

    fn eat(&mut self, kind: L) -> bool {
        if self.is(0, kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn error_here(&mut self, message: impl Into<String>) {
        let span = match self.nth(0) {
            Some(t) => t.span,
            None => {
                let end = self.text.len() as u32;
                Span::new(end, end)
            }
        };
        self.errors.push(SyntaxError::new(message, span));
    }

    fn describe(&self, n: usize) -> String {
        match self.nth(n) {
            Some(t) => format!("unexpected `{}`", self.text_of(t)),
            None => "unexpected end of file".to_string(),
        }
    }

    /// Reports the current token and puts it into an error node.
    fn bump_error(&mut self, message: impl Into<String>) {
        self.error_here(message);
        let m = self.start();
        self.bump();
        self.complete(m, K::Error);
    }

    // ---- source ---------------------------------------------------------

    pub fn source(&mut self) {
        while !self.at_end() {
            let before = self.pos;
            self.top_level();
            if self.pos == before {
                self.bump_error(self.describe(0));
            }
        }
    }

    fn top_level(&mut self) {
        match self.kind(0) {
            Some(L::At | L::AtLt) => self.annotation(),
            Some(L::Semicolon) => self.bump(),
            Some(L::RBrace | L::RParen | L::RBracket) => self.bump_error(self.describe(0)),
            Some(L::Ident) => {
                if self.is_word(0, "define")
                    || self.is_word(0, "extend")
                    || self.is_word(0, "annotate")
                {
                    self.definition();
                } else if self.dialect == Dialect::Bdef {
                    self.stmt();
                } else {
                    self.error_here(format!(
                        "{}: expected `define`, `extend` or `annotate`",
                        self.describe(0)
                    ));
                    self.stmt_as(K::Error);
                }
            }
            _ => self.bump_error(self.describe(0)),
        }
    }

    /// A definition: `define …`, `extend …` or `annotate …` with its header,
    /// its block and (in DDLS) the clauses after the block.
    fn definition(&mut self) {
        let m = self.start();
        let first = self.word(0).unwrap_or_default().to_ascii_lowercase();
        self.keyword();
        let mut words = vec![first.clone()];
        // Modifiers up to the name.
        while let Some(w) = self.word(0) {
            let lw = w.to_ascii_lowercase();
            let modifier = matches!(
                lw.as_str(),
                "root"
                    | "view"
                    | "entity"
                    | "custom"
                    | "abstract"
                    | "table"
                    | "function"
                    | "hierarchy"
                    | "role"
                    | "service"
                    | "transient"
                    | "external"
                    | "behavior"
                    | "for"
                    | "type"
                    | "structure"
                    | "aspect"
                    | "accesspolicy"
                    | "pfcg_mapping"
                    | "scalar"
                    | "simple"
                    | "projection"
                    | "writable"
            );
            // The last word before the name may itself look like a modifier
            // (`define service Service`): a modifier counts only if a word
            // or `{` follows that could be the name.
            if !modifier || !(self.kind(1) == Some(L::Ident)) {
                break;
            }
            // `define behavior for Travel alias T`: `for` is followed by the
            // name and stops the modifiers.
            words.push(lw.clone());
            self.keyword();
            if lw == "for" {
                break;
            }
        }
        let kind = definition_kind(&words);
        if self.kind(0) == Some(L::Ident) {
            let n = self.start();
            self.bump();
            self.complete(n, K::Name);
        } else {
            self.error_here(format!("{}: expected a name", self.describe(0)));
        }
        self.header(kind);
        if self.is(0, L::LBrace) {
            self.block(kind);
            self.after_block(kind);
        }
        self.eat(L::Semicolon);
        self.complete(m, kind);
    }

    /// The header of a definition, up to its block, `;` or the end.
    fn header(&mut self, kind: K) {
        loop {
            if self.at_end() || self.is(0, L::LBrace) || self.is(0, L::Semicolon) {
                return;
            }
            if !self.header_item(kind) {
                return;
            }
        }
    }

    /// One part of a header; false at a token that ends the header.
    fn header_item(&mut self, kind: K) -> bool {
        match self.kind(0) {
            Some(L::RBrace | L::RParen | L::RBracket) => return false,
            Some(L::LParen | L::LBracket) => {
                self.group();
                return true;
            }
            Some(L::At | L::AtLt) => {
                self.annotation();
                return true;
            }
            Some(L::Ident) => {}
            _ => {
                self.bump();
                return true;
            }
        }
        if self.is_word(0, "with") && self.is_word(1, "parameters") {
            self.params();
        } else if self.is_word(0, "as") && self.is_word(1, "select") {
            self.select_source();
        } else if self.is_word(0, "as") && self.is_word(1, "projection") {
            let m = self.start();
            self.keyword();
            self.keyword();
            self.eat_word("on");
            self.data_source();
            self.complete(m, K::ProjectionSource);
        } else if self.is_any_word(0, &["association", "composition"]) {
            self.association();
        } else if self.is_any_word(0, JOIN_WORDS) {
            self.join();
        } else if self.is_word(0, "where") && kind != K::BehaviorDef {
            self.clause(K::WhereClause, 1, true);
        } else if self.is_word(0, "with") && self.is_word(1, "default") {
            self.default_filter();
        } else if self.is_word(0, "redirected") {
            self.redirected();
        } else if self.is_word(0, "alias")
            || (self.is_word(0, "as")
                && self.kind(1) == Some(L::Ident)
                && !matches!(self.kind(2), Some(L::Ident | L::LParen)))
        {
            let m = self.start();
            self.keyword();
            if self.kind(0) == Some(L::Ident) {
                self.bump();
            }
            self.complete(m, K::Alias);
        } else {
            // Words without a dedicated structure (`provider contract …`,
            // `persistent table …`, `lock master`) stay plain identifiers.
            self.bump();
            self.selector_tail();
        }
        true
    }

    /// `=>` and `~` between names: `zcl_class=>method`.
    fn selector_tail(&mut self) {
        while self.is_punct(0, "=") && self.is_punct(1, ">") && self.glued(1) {
            self.bump();
            self.bump();
            if self.kind(0) == Some(L::Ident) {
                self.bump();
            }
        }
    }

    fn params(&mut self) {
        let m = self.start();
        self.keyword();
        self.keyword();
        loop {
            while self.is(0, L::At) || self.is(0, L::AtLt) {
                self.annotation();
            }
            if self.kind(0) != Some(L::Ident) {
                self.error_here(format!("{}: expected a parameter", self.describe(0)));
                break;
            }
            let p = self.start();
            self.bump();
            if self.is(0, L::Colon) {
                self.type_ref();
            } else {
                self.error_here(format!("{}: expected `:`", self.describe(0)));
            }
            while self.is(0, L::AtLt) {
                self.annotation();
            }
            self.complete(p, K::Param);
            if !self.eat(L::Comma) {
                break;
            }
        }
        self.complete(m, K::ParamList);
    }

    fn select_source(&mut self) {
        let m = self.start();
        self.keyword(); // as
        self.keyword(); // select
        self.eat_word("distinct");
        if !self.eat_word("from") {
            self.error_here(format!("{}: expected `from`", self.describe(0)));
        }
        self.data_source();
        self.complete(m, K::SelectSource);
    }

    /// A data source: name, parameter binding, alias.
    fn data_source(&mut self) {
        let m = self.start();
        if self.kind(0) == Some(L::Ident) {
            self.bump();
            if self.is(0, L::LParen) {
                self.args();
            }
        } else if self.is(0, L::LParen) {
            self.group();
        } else {
            self.error_here(format!("{}: expected a data source", self.describe(0)));
        }
        if self.is_word(0, "as") && self.kind(1) == Some(L::Ident) {
            let a = self.start();
            self.keyword();
            self.bump();
            self.complete(a, K::Alias);
        }
        self.complete(m, K::DataSource);
    }

    fn join(&mut self) {
        let m = self.start();
        while self.is_any_word(0, JOIN_WORDS) {
            let join = self.is_word(0, "join");
            self.keyword();
            if join {
                break;
            }
        }
        if self.is(0, L::LParen) {
            self.group();
        } else {
            self.data_source();
        }
        if self.is_word(0, "on") {
            self.clause(K::OnClause, 1, true);
        }
        self.complete(m, K::JoinClause);
    }

    /// `association [card] to [parent] T [as _A] on cond [with default
    /// filter cond]`, `composition [card] of T [as _A]`. In an element
    /// (`_A : association to T on …`) the alias is the element name.
    fn association(&mut self) {
        let m = self.start();
        self.keyword();
        let card = self.start();
        let mut any = false;
        if self.is(0, L::LBracket) {
            self.group();
            any = true;
        }
        let mut connector = false;
        while self.is_any_word(
            0,
            &["of", "many", "one", "exact", "exactly", "zero", "or", "to"],
        ) {
            // `to T`, `to parent T`, `of T` end the cardinality; the
            // connector itself stays outside of it.
            let w = self.word(0).unwrap_or_default().to_ascii_lowercase();
            let target_follows = self.kind(1) == Some(L::Ident)
                && !self.is_any_word(1, &["many", "one", "exact", "exactly", "zero", "to"]);
            if (w == "of" || w == "to") && target_follows {
                connector = true;
                break;
            }
            self.keyword();
            any = true;
        }
        if any {
            self.complete(card, K::Cardinality);
        } else {
            self.events.push(Event::Finish);
        }
        if connector {
            self.keyword();
            if self.is_word(0, "parent") && self.kind(1) == Some(L::Ident) {
                self.keyword();
            }
        }
        if self.kind(0) == Some(L::Ident) {
            self.data_source();
        } else {
            self.error_here(format!("{}: expected a target", self.describe(0)));
        }
        if self.is_word(0, "on") {
            self.clause(K::OnClause, 1, true);
        }
        if self.is_word(0, "with") && self.is_word(1, "default") {
            self.default_filter();
        }
        self.complete(m, K::AssociationDef);
    }

    fn default_filter(&mut self) {
        let m = self.start();
        self.keyword();
        self.keyword();
        self.eat_word("filter");
        self.cond_or_error();
        self.complete(m, K::DefaultFilter);
    }

    fn redirected(&mut self) {
        let m = self.start();
        while self.is_any_word(0, &["redirected", "to", "composition", "child", "parent"]) {
            self.keyword();
        }
        if self.kind(0) == Some(L::Ident) {
            self.bump();
        } else {
            self.error_here(format!("{}: expected an entity", self.describe(0)));
        }
        self.complete(m, K::RedirectedTo);
    }

    /// A clause of `words` keywords followed by a condition (or by an
    /// expression list for `group by`).
    fn clause(&mut self, kind: K, words: usize, cond: bool) {
        let m = self.start();
        for _ in 0..words {
            self.keyword();
        }
        if cond {
            self.cond_or_error();
        } else {
            loop {
                self.cond_or_error();
                if !self.eat(L::Comma) {
                    break;
                }
            }
        }
        self.complete(m, kind);
    }

    /// The clauses after the block of a DDLS view.
    fn after_block(&mut self, kind: K) {
        loop {
            if self.is_word(0, "where") {
                self.clause(K::WhereClause, 1, true);
            } else if self.is_word(0, "group") && self.is_word(1, "by") {
                self.clause(K::GroupByClause, 2, false);
            } else if self.is_word(0, "having") {
                self.clause(K::HavingClause, 1, true);
            } else if self.is_any_word(0, &["union", "except", "intersect"]) {
                let m = self.start();
                self.keyword();
                self.eat_word("all");
                self.header(kind);
                if self.is(0, L::LBrace) {
                    self.block(kind);
                }
                self.complete(m, K::UnionClause);
            } else if self.is_word(0, "implemented") {
                while self.kind(0) == Some(L::Ident) {
                    self.keyword();
                    self.selector_tail();
                }
            } else {
                return;
            }
        }
    }

    // ---- blocks -----------------------------------------------------------

    /// `{ … }` of a definition: elements in DDLS and DDLX, statements in
    /// BDEF, SRVD and DCL.
    fn block(&mut self, kind: K) {
        let m = self.start();
        self.bump(); // {
        self.depth += 1;
        let statements = matches!(self.dialect, Dialect::Bdef | Dialect::Srvd | Dialect::Dcl)
            || kind == K::OtherDef;
        while !self.at_end() && !self.is(0, L::RBrace) {
            let before = self.pos;
            if self.depth > MAX_DEPTH {
                self.bump_error("nesting too deep");
                continue;
            }
            if statements {
                self.stmt();
            } else {
                self.element();
            }
            if self.pos == before {
                self.bump_error(self.describe(0));
            }
        }
        self.depth -= 1;
        if !self.eat(L::RBrace) {
            self.error_here("missing `}`");
        }
        self.complete(m, K::Block);
    }

    /// A statement of BDEF, SRVD or DCL: words, groups and conditions up to
    /// `;`, or up to and including its block.
    fn stmt(&mut self) {
        self.stmt_as(K::Stmt);
    }

    fn stmt_as(&mut self, kind: K) {
        let m = self.start();
        while self.is(0, L::At) || self.is(0, L::AtLt) {
            self.annotation();
        }
        loop {
            match self.kind(0) {
                None | Some(L::RBrace) => break,
                Some(L::Semicolon) => {
                    self.bump();
                    break;
                }
                Some(L::LBrace) => {
                    self.block(K::Stmt);
                    self.eat(L::Semicolon);
                    break;
                }
                Some(L::LParen | L::LBracket) => self.group(),
                Some(L::RParen | L::RBracket) => self.bump_error(self.describe(0)),
                Some(L::At | L::AtLt) => self.annotation(),
                Some(L::Ident) if self.is_word(0, "where") => {
                    self.clause(K::WhereClause, 1, true);
                }
                Some(L::Ident) if self.is_any_word(0, &["as", "alias"]) => {
                    let a = self.start();
                    self.keyword();
                    if self.kind(0) == Some(L::Ident) {
                        self.bump();
                    }
                    self.complete(a, K::Alias);
                }
                Some(L::Ident) => {
                    self.bump();
                    self.selector_tail();
                }
                _ => self.bump(),
            }
        }
        self.complete(m, kind);
    }

    /// An element of a DDLS or DDLX block: annotations, `key`, an
    /// expression with alias, a type or redirection, up to `,` or `;`.
    fn element(&mut self) {
        let m = self.start();
        while self.is(0, L::At) {
            self.annotation();
        }
        if self.is(0, L::RBrace) {
            // Annotations before the end of the block.
            self.complete(m, K::Element);
            return;
        }
        while self.is_any_word(0, &["key", "virtual", "include"]) && self.next_starts_expression() {
            self.keyword();
        }
        if self.is(0, L::Punct) && self.is_punct(0, "*") {
            self.bump();
        } else if self.is_any_word(0, &["association", "composition"]) {
            self.association();
        } else {
            self.expr_or_error();
        }
        if self.is_word(0, "as") && self.kind(1) == Some(L::Ident) {
            let a = self.start();
            self.keyword();
            self.bump();
            self.complete(a, K::Alias);
        }
        if self.is(0, L::Colon) {
            if self.is_word(1, "redirected") {
                self.bump();
                self.redirected();
            } else if self.is_any_word(1, &["association", "composition"]) {
                self.bump();
                self.association();
            } else if self.is_word(1, "localized") {
                self.bump();
                self.keyword();
            } else {
                self.type_ref();
            }
        }
        while self.is(0, L::AtLt) {
            self.annotation();
        }
        if !self.eat(L::Comma) && !self.eat(L::Semicolon) && !self.is(0, L::RBrace) {
            // Recover at the next separator.
            self.error_here(format!("{}: expected `,` or `}}`", self.describe(0)));
            let e = self.start();
            while !self.at_end()
                && !self.is(0, L::Comma)
                && !self.is(0, L::Semicolon)
                && !self.is(0, L::RBrace)
            {
                if self.is(0, L::LParen) || self.is(0, L::LBracket) || self.is(0, L::LBrace) {
                    self.group();
                } else {
                    self.bump();
                }
            }
            self.complete(e, K::Error);
            if !self.eat(L::Comma) {
                self.eat(L::Semicolon);
            }
        }
        self.complete(m, K::Element);
    }

    /// Whether the token after a `key`/`virtual` word starts an
    /// expression, so the word is a keyword and not a field named `key`.
    fn next_starts_expression(&self) -> bool {
        match self.kind(1) {
            Some(L::Ident | L::DollarIdent | L::Number | L::String | L::LParen) => true,
            Some(L::Colon) => self.kind(2) == Some(L::Ident) && self.glued(2),
            _ => false,
        }
    }

    /// `: type`, where type is `abap.char( 10 )`, a data element or a
    /// generic group.
    fn type_ref(&mut self) {
        let m = self.start();
        self.bump(); // :
        self.type_name();
        self.complete(m, K::TypeRef);
    }

    fn type_name(&mut self) {
        if self.kind(0) == Some(L::Ident) {
            self.bump();
            while self.is(0, L::Dot) && self.kind(1) == Some(L::Ident) {
                self.bump();
                self.bump();
            }
            if self.is(0, L::LParen) {
                self.group();
            }
        } else {
            self.error_here(format!("{}: expected a type", self.describe(0)));
        }
    }

    /// A bracketed group kept as it is, with nested groups.
    fn group(&mut self) {
        let m = self.start();
        let close = match self.kind(0) {
            Some(L::LParen) => L::RParen,
            Some(L::LBracket) => L::RBracket,
            _ => L::RBrace,
        };
        self.bump();
        self.depth += 1;
        while !self.at_end() && !self.is(0, close) {
            match self.kind(0) {
                Some(L::LParen | L::LBracket | L::LBrace) if self.depth < MAX_DEPTH => self.group(),
                Some(L::RParen | L::RBracket | L::RBrace) => {
                    // A closing bracket of the wrong kind: report it and end
                    // the group if it closes an outer one.
                    if self.is(0, L::RBrace) && close != L::RBrace {
                        break;
                    }
                    self.bump_error(self.describe(0));
                }
                Some(L::At | L::AtLt) => self.annotation(),
                _ => self.bump(),
            }
        }
        self.depth -= 1;
        if !self.eat(close) {
            self.error_here(format!(
                "missing `{}`",
                match close {
                    L::RParen => ")",
                    L::RBracket => "]",
                    _ => "}",
                }
            ));
        }
        self.complete(m, K::Group);
    }

    // ---- annotations ------------------------------------------------------

    fn annotation(&mut self) {
        let m = self.start();
        self.bump(); // @ or @<
        if self.kind(0) == Some(L::Ident) {
            self.annotation_name();
            if self.is(0, L::Colon) {
                self.bump();
                self.annotation_value();
            }
        } else {
            self.error_here(format!("{}: expected an annotation name", self.describe(0)));
        }
        self.complete(m, K::Annotation);
    }

    fn annotation_name(&mut self) {
        let m = self.start();
        self.bump();
        while self.is(0, L::Dot) && self.kind(1) == Some(L::Ident) {
            self.bump();
            self.bump();
        }
        self.complete(m, K::AnnotationName);
    }

    fn annotation_value(&mut self) {
        if self.depth > MAX_DEPTH {
            self.bump_error("nesting too deep");
            return;
        }
        self.depth += 1;
        match self.kind(0) {
            Some(L::LBracket) => {
                let m = self.start();
                self.bump();
                while !self.at_end() && !self.is(0, L::RBracket) {
                    let before = self.pos;
                    self.annotation_value();
                    if !self.eat(L::Comma) {
                        break;
                    }
                    if self.pos == before {
                        break;
                    }
                }
                if !self.eat(L::RBracket) {
                    self.error_here(format!("{}: expected `]`", self.describe(0)));
                }
                self.complete(m, K::AnnotationArray);
            }
            Some(L::LBrace) => {
                let m = self.start();
                self.bump();
                while self.kind(0) == Some(L::Ident) {
                    let p = self.start();
                    self.annotation_name();
                    if self.is(0, L::Colon) {
                        self.bump();
                        self.annotation_value();
                    }
                    self.complete(p, K::AnnotationProperty);
                    if !self.eat(L::Comma) {
                        break;
                    }
                }
                if !self.eat(L::RBrace) {
                    self.error_here(format!("{}: expected `}}`", self.describe(0)));
                }
                self.complete(m, K::AnnotationObject);
            }
            Some(L::String | L::Number | L::EnumValue) => {
                let m = self.start();
                self.bump();
                self.complete(m, K::Literal);
            }
            Some(L::Punct) if self.is_punct(0, "#") && self.is(1, L::LParen) => {
                // `#(ElementName)`: a reference to an element.
                let m = self.start();
                self.bump();
                self.group();
                self.complete(m, K::Literal);
            }
            Some(L::Punct) if self.is_punct(0, "-") && self.is(1, L::Number) => {
                let m = self.start();
                self.bump();
                self.bump();
                self.complete(m, K::Literal);
            }
            Some(L::Ident) => {
                // `true`, `false`, or an element reference.
                let m = self.start();
                self.bump();
                while self.is(0, L::Dot) && self.kind(1) == Some(L::Ident) {
                    self.bump();
                    self.bump();
                }
                self.complete(m, K::PathExpr);
            }
            _ => self.error_here(format!(
                "{}: expected an annotation value",
                self.describe(0)
            )),
        }
        self.depth -= 1;
    }

    // ---- expressions ------------------------------------------------------

    fn expr_or_error(&mut self) {
        if !self.expr(0) {
            self.error_here(format!("{}: expected an expression", self.describe(0)));
        }
    }

    fn cond_or_error(&mut self) {
        if !self.expr(0) {
            self.error_here(format!("{}: expected a condition", self.describe(0)));
        }
    }

    /// An expression or condition with operators binding at least as
    /// strongly as `min`: 1 `or`, 2 `and`, 3 `not`, 4 comparison, 5 `+ -`,
    /// 6 `* /`, 7 unary minus.
    fn expr(&mut self, min: u8) -> bool {
        if self.depth > MAX_DEPTH {
            return false;
        }
        self.depth += 1;
        let ok = self.expr_inner(min);
        self.depth -= 1;
        ok
    }

    fn expr_inner(&mut self, min: u8) -> bool {
        let start = self.here();
        if self.is_word(0, "not") && min <= 3 {
            self.keyword();
            if !self.expr(3) {
                return false;
            }
            self.wrap(start, K::NotExpr);
        } else if self.is_punct(0, "-") && !self.is(1, L::Punct) {
            self.bump();
            if !self.expr(7) {
                return false;
            }
            self.wrap(start, K::UnaryExpr);
        } else if !self.primary() {
            return false;
        }
        loop {
            if self.is_word(0, "or") && min <= 1 {
                self.keyword();
                if !self.expr(2) {
                    return false;
                }
                self.wrap(start, K::LogicalExpr);
            } else if self.is_word(0, "and") && min <= 2 {
                self.keyword();
                if !self.expr(3) {
                    return false;
                }
                self.wrap(start, K::LogicalExpr);
            } else if min <= 4 && self.comparison_op() > 0 {
                let n = self.comparison_op();
                for _ in 0..n {
                    self.bump();
                }
                if !self.expr(5) {
                    return false;
                }
                self.wrap(start, K::ComparisonExpr);
            } else if min <= 4 && self.is_word(0, "is") {
                self.keyword();
                self.eat_word("not");
                if !(self.eat_word("null") || self.eat_word("initial")) {
                    self.error_here(format!(
                        "{}: expected `null` or `initial`",
                        self.describe(0)
                    ));
                }
                self.wrap(start, K::ComparisonExpr);
            } else if min <= 4
                && (self.is_any_word(0, &["between", "like", "in"])
                    || (self.is_word(0, "not") && self.is_any_word(1, &["between", "like", "in"])))
            {
                self.eat_word("not");
                let op = self.word(0).unwrap_or_default().to_ascii_lowercase();
                self.keyword();
                if op == "in" && self.is(0, L::LParen) {
                    self.group();
                } else if !self.expr(5) {
                    return false;
                }
                if op == "between" {
                    if !self.eat_word("and") {
                        self.error_here(format!("{}: expected `and`", self.describe(0)));
                    } else if !self.expr(5) {
                        return false;
                    }
                }
                if op == "like" && self.eat_word("escape") && !self.expr(5) {
                    return false;
                }
                self.wrap(start, K::ComparisonExpr);
            } else if min <= 5
                && (self.is_punct(0, "+") || (self.is_punct(0, "-") && !self.is(1, L::Punct)))
            {
                self.bump();
                if !self.expr(6) {
                    return false;
                }
                self.wrap(start, K::BinaryExpr);
            } else if min <= 6 && (self.is_punct(0, "*") || self.is_punct(0, "/")) {
                self.bump();
                if !self.expr(7) {
                    return false;
                }
                self.wrap(start, K::BinaryExpr);
            } else {
                return true;
            }
        }
    }

    /// The number of tokens of the comparison operator at the cursor, or 0.
    fn comparison_op(&self) -> usize {
        let two = |a: &str, b: &str| self.is_punct(0, a) && self.is_punct(1, b) && self.glued(1);
        if two("<", "=") || two(">", "=") || two("<", ">") || two("!", "=") {
            2
        } else if (self.is_punct(0, "=") && !(self.is_punct(1, ">") && self.glued(1)))
            || self.is_punct(0, "<")
            || self.is_punct(0, ">")
        {
            1
        } else {
            0
        }
    }

    fn primary(&mut self) -> bool {
        let start = self.here();
        match self.kind(0) {
            Some(L::Number | L::String | L::EnumValue) => {
                self.bump();
                // Typed literal of a domain: `#DOMAIN.'value'`.
                if self.is(0, L::Dot) && self.kind(1) == Some(L::String) && self.glued(1) {
                    self.bump();
                    self.bump();
                }
                self.wrap(start, K::Literal);
                true
            }
            Some(L::Colon) if self.kind(1) == Some(L::Ident) => {
                self.bump();
                self.bump();
                self.wrap(start, K::ParamRef);
                true
            }
            Some(L::LParen) => {
                self.bump();
                if !self.expr(0) {
                    return false;
                }
                if !self.eat(L::RParen) {
                    return false;
                }
                self.wrap(start, K::ParenExpr);
                true
            }
            Some(L::DollarIdent) => self.path(),
            Some(L::Ident) => {
                if self.is_word(0, "case") && !self.is(1, L::Dot) && !self.is(1, L::Comma) {
                    return self.case();
                }
                if self.is_word(0, "inheriting") && self.is_word(1, "conditions") {
                    return self.inherit_condition();
                }
                if self.is_word(0, "cast") && self.is(1, L::LParen) {
                    return self.cast();
                }
                let not_function = [
                    "and", "or", "not", "then", "else", "when", "as", "in", "on", "where",
                    "having", "like", "between", "is",
                ];
                if self.is(1, L::LParen) && !self.is_any_word(0, &not_function) {
                    // Functions, also those named like keywords: `left( s, 2 )`,
                    // and associations with parameters: `_a( p : 1 ).x`.
                    self.bump();
                    self.args();
                    self.wrap(start, K::CallExpr);
                    if self.is(0, L::Dot) && self.kind(1) == Some(L::Ident) {
                        self.path_tail();
                        self.wrap(start, K::PathExpr);
                    }
                    return true;
                }
                if self.is_any_word(0, CLAUSE_WORDS) && !self.is(1, L::Dot) {
                    // A clause keyword where an operand was expected.
                    return false;
                }
                self.path()
            }
            _ => false,
        }
    }

    /// An inherited condition of a DCL role, an operand of the condition:
    /// `inheriting conditions from (entity <name> | super) [default true |
    /// default false] [replacing { … }]`.
    fn inherit_condition(&mut self) -> bool {
        let start = self.here();
        self.keyword();
        self.keyword();
        if !self.eat_word("from") {
            return false;
        }
        if self.is_word(0, "entity") {
            self.keyword();
            if self.kind(0) != Some(L::Ident) || !self.path() {
                return false;
            }
        } else if self.is_word(0, "super") {
            self.keyword();
        } else {
            return false;
        }
        loop {
            if self.is_word(0, "default") && self.is_any_word(1, &["true", "false"]) {
                self.keyword();
                self.keyword();
            } else if self.is_word(0, "replacing") && self.is(1, L::LBrace) {
                self.keyword();
                self.group();
            } else {
                break;
            }
        }
        self.wrap(start, K::InheritExpr);
        true
    }

    /// `a.b._c[filter].d`, `$projection.x`, typed literal `abap.char'X'`.
    fn path(&mut self) -> bool {
        let start = self.here();
        self.bump();
        self.path_tail();
        if self.is(0, L::String) && self.glued(0) {
            self.bump();
            self.wrap(start, K::Literal);
        } else {
            self.wrap(start, K::PathExpr);
        }
        true
    }

    /// Filters and `.name` steps after the first name of a path; `.#VALUE`
    /// of an enumerated type.
    fn path_tail(&mut self) {
        loop {
            if self.is(0, L::LBracket) {
                let f = self.here();
                self.group();
                self.wrap(f, K::PathFilter);
            } else if self.is(0, L::Dot)
                && (matches!(self.kind(1), Some(L::Ident | L::DollarIdent | L::EnumValue))
                    || self.is_punct(1, "*"))
            {
                self.bump();
                self.bump();
            } else {
                break;
            }
        }
    }

    /// `( args )`: `*`, `distinct`, expressions and named arguments
    /// `p : value`, `p => value`.
    fn args(&mut self) {
        let m = self.start();
        self.bump(); // (
        loop {
            if self.is(0, L::RParen) || self.at_end() {
                break;
            }
            if self.is_punct(0, "*") {
                self.bump();
            } else if self.kind(0) == Some(L::Ident)
                && (self.is(1, L::Colon)
                    || (self.is_punct(1, "=") && self.is_punct(2, ">") && self.glued(2)))
            {
                let n = self.start();
                self.bump();
                if self.is(0, L::Colon) {
                    self.bump();
                } else {
                    self.bump();
                    self.bump();
                }
                self.expr_or_error();
                self.complete(n, K::NamedArg);
            } else {
                if self.is_any_word(0, &["distinct", "all"])
                    && !matches!(self.kind(1), Some(L::Comma | L::RParen))
                {
                    self.keyword();
                }
                if !self.expr(0) {
                    self.error_here(format!("{}: expected an argument", self.describe(0)));
                    break;
                }
                // `substring( a, 1, 2 )`, `cast`-like `as` inside functions.
                if self.is_word(0, "as") {
                    self.keyword();
                    self.type_name();
                }
            }
            if !self.eat(L::Comma) {
                break;
            }
        }
        if !self.eat(L::RParen) {
            self.error_here(format!("{}: expected `)`", self.describe(0)));
            // Skip to the closing parenthesis on this level.
            let e = self.start();
            let mut depth = 0u32;
            while let Some(k) = self.kind(0) {
                match k {
                    L::LParen => depth += 1,
                    L::RParen if depth == 0 => break,
                    L::RParen => depth -= 1,
                    L::RBrace | L::Semicolon => break,
                    _ => {}
                }
                self.bump();
            }
            self.complete(e, K::Error);
            self.eat(L::RParen);
        }
        self.complete(m, K::ArgList);
    }

    fn case(&mut self) -> bool {
        let start = self.here();
        self.keyword();
        if !self.is_word(0, "when") && !self.expr(0) {
            return false;
        }
        while self.is_word(0, "when") {
            let w = self.start();
            self.keyword();
            if !self.expr(0) {
                return false;
            }
            if !self.eat_word("then") {
                self.error_here(format!("{}: expected `then`", self.describe(0)));
            } else if !self.expr(0) {
                return false;
            }
            self.complete(w, K::WhenClause);
        }
        if self.is_word(0, "else") {
            let e = self.start();
            self.keyword();
            if !self.expr(0) {
                return false;
            }
            self.complete(e, K::ElseClause);
        }
        if !self.eat_word("end") {
            self.error_here(format!("{}: expected `end`", self.describe(0)));
        }
        self.wrap(start, K::CaseExpr);
        true
    }

    fn cast(&mut self) -> bool {
        let start = self.here();
        self.keyword();
        self.bump(); // (
        if !self.expr(0) {
            return false;
        }
        if !self.eat_word("as") {
            self.error_here(format!("{}: expected `as`", self.describe(0)));
        } else {
            self.type_name();
        }
        if self.eat_word("preserving") {
            self.eat_word("type");
        }
        if !self.eat(L::RParen) {
            self.error_here(format!("{}: expected `)`", self.describe(0)));
        }
        self.wrap(start, K::CastExpr);
        true
    }
}

/// The node kind of a definition from its leading words.
fn definition_kind(words: &[String]) -> K {
    let has = |w: &str| words.iter().any(|x| x == w);
    match words.first().map(String::as_str) {
        Some("extend") => K::ExtendDef,
        Some("annotate") => K::AnnotateDef,
        _ if has("behavior") => K::BehaviorDef,
        _ if has("service") => K::ServiceDef,
        _ if has("role") => K::RoleDef,
        _ if has("custom") => K::CustomEntityDef,
        _ if has("abstract") => K::AbstractEntityDef,
        _ if has("function") => K::TableFunctionDef,
        _ if has("hierarchy") => K::HierarchyDef,
        _ if has("view") && has("entity") => K::ViewEntityDef,
        _ if has("view") => K::ViewDef,
        _ => K::OtherDef,
    }
}
