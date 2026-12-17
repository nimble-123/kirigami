//! Built-in rules for Open SQL: data sources with joins, SQL expressions
//! and SQL conditions.

use super::SyntaxKind as K;
use super::expr::COMPARISON_OPS;
use super::matcher::{Matcher, is_operator_word};
use abap_syntax::abap::TokenKind as L;

/// Words that end an SQL operand: they start a clause or are operators.
const SQL_STOP: &[&str] = &[
    "FROM",
    "INTO",
    "APPENDING",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "UP",
    "FIELDS",
    "FOR",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "BYPASSING",
    "CLIENT",
    "CONNECTION",
    "PACKAGE",
    "OFFSET",
    "USING",
    "WITH",
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "JOIN",
    "ON",
    "AS",
    "AND",
    "OR",
    "NOT",
    "ASCENDING",
    "DESCENDING",
    "SET",
    "VALUES",
    "INDICATORS",
    "ROWS",
    "END",
    "WHEN",
    "THEN",
    "ELSE",
    "IS",
    "IN",
    "LIKE",
    "BETWEEN",
    "ESCAPE",
    "PRIVILEGED",
    "EXTENDED",
    "SINGLE",
    "DISTINCT",
    "ACCEPTING",
];

/// Words that cannot be the name of a data source.
const SOURCE_STOP: &[&str] = &[
    "WHERE",
    "INTO",
    "FIELDS",
    "GROUP",
    "ORDER",
    "UP",
    "APPENDING",
    "INNER",
    "LEFT",
    "RIGHT",
    "JOIN",
    "ON",
    "AS",
    "UNION",
    "HAVING",
    "SET",
    "VALUES",
];

/// Words before `JOIN`: the join type and the cardinality.
const JOIN_WORDS: &[&str] = &[
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "OUTER",
    "EXCEPTION",
    "MANY",
    "ONE",
    "EXACT",
    "TO",
];

/// Hierarchy generator and navigators used as a data source.
const HIERARCHY_SOURCES: &[&str] = &[
    "HIERARCHY",
    "HIERARCHY_DESCENDANTS",
    "HIERARCHY_ANCESTORS",
    "HIERARCHY_SIBLINGS",
    "HIERARCHY_DESCENDANTS_AGGREGATE",
    "HIERARCHY_ANCESTORS_AGGREGATE",
];

const SQL_BINARY: &[&str] = &["+", "-", "*", "/", "&&"];

fn one_of(word: &str, list: &[&str]) -> bool {
    list.iter().any(|w| w.eq_ignore_ascii_case(word))
}

impl Matcher<'_> {
    // ---- sources -------------------------------------------------------

    /// A data source with joins: `scarr AS c INNER JOIN spfli AS p ON …`.
    pub fn sql_source(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            if !p.sql_source_primary() {
                return false;
            }
            loop {
                let j = p.start();
                let before = p.mark();
                let mut kw = 0;
                let cross = p.is_word(0, "CROSS");
                while p.word(0).is_some_and(|w| one_of(w, JOIN_WORDS)) {
                    p.bump(K::Keyword);
                    kw += 1;
                }
                if !p.is_word(0, "JOIN") {
                    p.restore(before);
                    p.abandon(j);
                    break;
                }
                let _ = kw;
                p.bump(K::Keyword);
                if !p.sql_source_primary() {
                    return false;
                }
                // A join as the right side: `a LEFT JOIN b INNER JOIN c ON … ON …`.
                while !cross && p.starts_join() {
                    if !p.sql_join_tail() {
                        return false;
                    }
                }
                if p.is_word(0, "ON") {
                    p.bump(K::Keyword);
                    if !p.sql_cond() {
                        return false;
                    }
                }
                p.complete(j, K::SqlJoin);
            }
            p.complete(m, K::SqlSource);
            true
        })
    }

    /// Whether a join (its keywords and `JOIN`) starts here.
    fn starts_join(&self) -> bool {
        let mut i = 0;
        while self.word(i).is_some_and(|w| one_of(w, JOIN_WORDS)) {
            i += 1;
        }
        self.is_word(i, "JOIN")
    }

    /// One join of a nested join: keywords, `JOIN`, the source and `ON`.
    fn sql_join_tail(&mut self) -> bool {
        let j = self.start();
        while self.word(0).is_some_and(|w| one_of(w, JOIN_WORDS)) {
            self.bump(K::Keyword);
        }
        self.bump(K::Keyword);
        if !self.sql_source_primary() {
            return false;
        }
        while self.starts_join() {
            if !self.sql_join_tail() {
                return false;
            }
        }
        if self.is_word(0, "ON") {
            self.bump(K::Keyword);
            if !self.sql_cond() {
                return false;
            }
        }
        self.complete(j, K::SqlJoin);
        true
    }

    fn sql_source_primary(&mut self) -> bool {
        self.nested(|p| {
            if p.is_kind(0, L::LParen) && !p.dynamic_is_next() {
                p.bump(K::LParen);
                if !p.sql_source() || !p.is_kind(0, L::RParen) {
                    return false;
                }
                p.bump(K::RParen);
            } else if p.is_kind(0, L::LParen) {
                if !p.dynamic() {
                    return false;
                }
            } else if p.is_kind(0, L::At) {
                p.bump(K::At);
                if !p.operand() {
                    return false;
                }
            } else if p.word(0).is_some_and(|w| one_of(w, HIERARCHY_SOURCES))
                && p.is_kind(1, L::LParen)
            {
                // Hierarchy generator or navigator: `HIERARCHY( SOURCE … )`.
                p.bump(K::Keyword);
                if !p.balanced() {
                    return false;
                }
            } else {
                match p.word(0) {
                    Some(w) if !is_operator_word(w) && !one_of(w, SOURCE_STOP) => {}
                    _ => return false,
                }
                if p.is_word(0, "CROSS") && p.is_word(1, "JOIN") {
                    return false;
                }
                if !p.type_name() {
                    return false;
                }
                // CDS view with parameters: `view( p = @x, q = 1 )`.
                if p.is_kind(0, L::LParen) && p.glued(0) && !p.sql_args() {
                    return false;
                }
                // Path expression: `view\_assoc[ filter ]\_next`.
                if p.is_kind(0, L::LBracket) && p.glued(0) && !p.balanced() {
                    return false;
                }
                while p.word(0).is_some_and(|w| w.starts_with('\\')) {
                    p.bump(K::Ident);
                    if p.is_kind(0, L::LBracket) && !p.balanced() {
                        return false;
                    }
                }
            }
            // `WITH PRIVILEGED ACCESS` of a CDS entity, before or after the alias
            p.privileged_access();
            if p.is_word(0, "AS") && p.word(1).is_some() {
                p.bump(K::Keyword);
                p.bump(K::Ident);
            }
            p.privileged_access();
            if p.is_word(0, "DECLARE") && p.is_word(1, "CLIENT") && p.word(2).is_some() {
                p.bump(K::Keyword);
                p.bump(K::Keyword);
                p.bump(K::Ident);
            }
            true
        })
    }

    /// `WITH PRIVILEGED ACCESS` after a data source.
    fn privileged_access(&mut self) {
        if self.is_word(0, "WITH") && self.is_word(1, "PRIVILEGED") && self.is_word(2, "ACCESS") {
            for _ in 0..3 {
                self.bump(K::Keyword);
            }
        }
    }

    fn dynamic_is_next(&self) -> bool {
        self.is_kind(0, L::LParen)
            && self
                .nth(1)
                .is_some_and(|t| matches!(t.kind, L::Word | L::CharLiteral))
            && self.is_kind(2, L::RParen)
            && !self.is_word(1, "SELECT")
    }

    /// `( a = @x, b = 1 )` or `( x, y )`.
    fn sql_args(&mut self) -> bool {
        let m = self.start();
        self.bump(K::LParen);
        loop {
            if self.is_kind(0, L::RParen) {
                break;
            }
            let n = self.start();
            if self.word(0).is_some() && self.word(1) == Some("=") {
                self.bump(K::Ident);
                self.bump(K::Operator);
                if !self.sql_expr() {
                    return false;
                }
                self.complete(n, K::NamedArg);
            } else {
                self.abandon(n);
                if self.is_word(0, "DISTINCT") {
                    self.bump(K::Keyword);
                }
                if self.word(0) == Some("*") {
                    self.bump(K::Operator);
                } else if !self.sql_expr() {
                    return false;
                }
            }
            // `string_agg( x, ',' ORDER BY y )`, `CAST( x AS t )`.
            while let Some(w) = self.word(0) {
                if one_of(
                    w,
                    &[
                        "AS",
                        "ORDER",
                        "BY",
                        "ASCENDING",
                        "DESCENDING",
                        "PRESERVING",
                        "TYPE",
                    ],
                ) {
                    self.bump(K::Keyword);
                    if self.word(0).is_some()
                        && !one_of(
                            self.word(0).unwrap_or(""),
                            &["ORDER", "BY", "PRESERVING", "TYPE"],
                        )
                        && !self.sql_expr()
                    {
                        return false;
                    }
                } else {
                    break;
                }
            }
            if self.is_kind(0, L::Comma) {
                self.bump(K::Comma);
            } else if !self.is_kind(0, L::RParen) {
                return false;
            }
        }
        self.bump(K::RParen);
        self.complete(m, K::ArgList);
        true
    }

    // ---- expressions ---------------------------------------------------

    pub fn sql_expr(&mut self) -> bool {
        self.nested(|p| {
            let m = p.start();
            if !p.sql_unary() {
                return false;
            }
            let mut binary = false;
            while p.word(0).is_some_and(|w| one_of(w, SQL_BINARY)) && p.nth(1).is_some() {
                let before = p.mark();
                p.bump(K::Operator);
                if !p.sql_unary() {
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

    fn sql_unary(&mut self) -> bool {
        if self.word(0) == Some("-") && self.nth(1).is_some() {
            let m = self.start();
            self.bump(K::Operator);
            if !self.sql_operand() {
                return false;
            }
            self.complete(m, K::UnaryExpr);
            return true;
        }
        self.sql_operand()
    }

    fn sql_operand(&mut self) -> bool {
        self.nested(|p| {
            let Some(t) = p.peek() else {
                return false;
            };
            let at = t.kind == L::At || (t.kind == L::Word && p.text_of(t) == "@");
            match t.kind {
                _ if at => {
                    let m = p.start();
                    p.bump(K::At);
                    let ok = if p.is_kind(0, L::LParen) {
                        p.bump(K::LParen);
                        let ok = p.expr() && p.is_kind(0, L::RParen);
                        if ok {
                            p.bump(K::RParen);
                        }
                        ok
                    } else {
                        p.target()
                    };
                    if !ok {
                        return false;
                    }
                    p.complete(m, K::SqlHost);
                    true
                }
                L::CharLiteral | L::StringLiteral => p.literal(),
                L::LParen => {
                    if p.is_word(1, "SELECT") {
                        p.bump(K::LParen);
                        if !p.rule("sql_subquery") || !p.is_kind(0, L::RParen) {
                            return false;
                        }
                        p.bump(K::RParen);
                        return true;
                    }
                    // `( a + b )` or a tuple `( a, b )`.
                    let m = p.start();
                    p.bump(K::LParen);
                    loop {
                        if !p.sql_expr() {
                            return false;
                        }
                        if p.is_kind(0, L::Comma) {
                            p.bump(K::Comma);
                        } else {
                            break;
                        }
                    }
                    if !p.is_kind(0, L::RParen) {
                        return false;
                    }
                    p.bump(K::RParen);
                    p.complete(m, K::ParenExpr);
                    true
                }
                L::Word => {
                    let w = p.text_of(t);
                    if w.bytes().all(|c| c.is_ascii_digit()) {
                        p.bump(K::Number);
                        return true;
                    }
                    if w.eq_ignore_ascii_case("CASE") {
                        return p.sql_case();
                    }
                    if is_operator_word(w) && w != "*" {
                        return false;
                    }
                    // Typed literal: char`X`, int8`1`, datn`20240102`.
                    if p.nth(1).is_some_and(|n| {
                        n.glued && matches!(n.kind, L::StringLiteral | L::CharLiteral)
                    }) {
                        let m = p.start();
                        p.bump(K::Keyword);
                        p.bump_plain();
                        p.complete(m, K::Literal);
                        return true;
                    }
                    let call = p.is_kind(1, L::LParen) && p.glued(1);
                    if one_of(w, SQL_STOP) && !call && !p.stop_word_is_column() {
                        return false;
                    }
                    if call {
                        let m = p.start();
                        p.bump(K::Ident);
                        if !p.sql_args() {
                            return false;
                        }
                        // Window function: `COUNT( * ) OVER( … )`.
                        if p.is_word(0, "OVER") && p.is_kind(1, L::LParen) {
                            p.bump(K::Keyword);
                            if !p.balanced() {
                                return false;
                            }
                        }
                        p.complete(m, K::SqlFunc);
                        return true;
                    }
                    let m = p.start();
                    p.split_word();
                    loop {
                        if p.is_kind(0, L::Selector) && p.glued(0) && p.word(1).is_some() {
                            p.bump(K::Selector);
                            p.split_word();
                        } else if p.is_kind(0, L::LBracket) && p.glued(0) {
                            // Path expression filter: `\_assoc[ (*) ]`.
                            if !p.balanced() {
                                return false;
                            }
                        } else if p.word(0).is_some_and(|w| w.starts_with('\\')) && p.glued(0) {
                            p.bump(K::Ident);
                        } else if p.word(0).is_some_and(|w| w.starts_with('-') && w.len() > 1)
                            && p.glued(0)
                        {
                            let t = p.peek().map(|t| t.span.start).unwrap_or(0);
                            p.token(K::Dash, abap_syntax::Span::new(t, t + 1));
                            p.split_word_tail();
                        } else {
                            break;
                        }
                    }
                    p.complete(m, K::PathExpr);
                    true
                }
                _ => false,
            }
        })
    }

    /// Whether the SQL keyword at the current position is used as a column
    /// name: it stands before a comma, a parenthesis, a comparison, another
    /// clause or the end of the statement.
    fn stop_word_is_column(&self) -> bool {
        match self.nth(1) {
            None => true,
            Some(t) => match t.kind {
                L::Comma | L::RParen | L::Selector => true,
                L::Word => {
                    let w = self.text_of(t);
                    one_of(w, COMPARISON_OPS) || one_of(w, SQL_STOP)
                }
                _ => false,
            },
        }
    }

    /// Consumes a balanced group `( … )` or `[ … ]` as plain tokens.
    pub(crate) fn balanced(&mut self) -> bool {
        let mut depth = 0u32;
        while let Some(t) = self.peek() {
            match t.kind {
                L::LParen | L::LBracket => depth += 1,
                L::RParen | L::RBracket => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump_plain();
            if depth == 0 {
                return true;
            }
        }
        false
    }

    fn sql_case(&mut self) -> bool {
        let m = self.start();
        self.bump(K::Keyword);
        let simple = !self.is_word(0, "WHEN");
        if simple && !self.sql_expr() {
            return false;
        }
        while self.is_word(0, "WHEN") {
            self.bump(K::Keyword);
            let ok = if simple {
                self.sql_expr()
            } else {
                self.sql_cond()
            };
            if !ok || !self.is_word(0, "THEN") {
                return false;
            }
            self.bump(K::Keyword);
            if !self.sql_expr() {
                return false;
            }
        }
        if self.is_word(0, "ELSE") {
            self.bump(K::Keyword);
            if !self.sql_expr() {
                return false;
            }
        }
        if !self.is_word(0, "END") {
            return false;
        }
        self.bump(K::Keyword);
        self.complete(m, K::SqlCase);
        true
    }

    // ---- conditions ----------------------------------------------------

    pub fn sql_cond(&mut self) -> bool {
        self.nested(|p| p.sql_logical(&["OR"], |p| p.sql_logical(&["AND"], |p| p.sql_not())))
    }

    fn sql_logical(&mut self, ops: &[&str], next: impl Fn(&mut Self) -> bool) -> bool {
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

    fn sql_not(&mut self) -> bool {
        self.nested(|p| {
            if p.is_word(0, "NOT") {
                let m = p.start();
                p.bump(K::Keyword);
                if !p.sql_not() {
                    return false;
                }
                p.complete(m, K::NotExpr);
                return true;
            }
            if p.is_word(0, "EXISTS") && p.is_kind(1, L::LParen) {
                let m = p.start();
                p.bump(K::Keyword);
                p.bump(K::LParen);
                if !p.rule("sql_subquery") || !p.is_kind(0, L::RParen) {
                    return false;
                }
                p.bump(K::RParen);
                p.complete(m, K::ComparisonExpr);
                return true;
            }
            if p.dynamic_is_next() {
                let before = p.mark();
                if p.dynamic() {
                    let next_is_op = p.word(0).is_some_and(|w| one_of(w, COMPARISON_OPS));
                    if !next_is_op {
                        return true;
                    }
                }
                p.restore(before);
            }
            if p.is_kind(0, L::LParen) && !p.is_word(1, "SELECT") {
                let before = p.mark();
                let m = p.start();
                p.bump(K::LParen);
                if p.sql_cond() && p.is_kind(0, L::RParen) {
                    p.bump(K::RParen);
                    let continues = p.word(0).is_some_and(|w| {
                        one_of(w, COMPARISON_OPS)
                            || one_of(w, SQL_BINARY)
                            || one_of(w, &["IS", "IN", "LIKE", "BETWEEN"])
                    });
                    if !continues {
                        p.complete(m, K::ParenExpr);
                        return true;
                    }
                }
                p.restore(before);
            }
            p.sql_comparison()
        })
    }

    fn sql_comparison(&mut self) -> bool {
        let m = self.start();
        if !self.sql_expr() {
            return false;
        }
        let Some(w) = self.word(0) else {
            return false;
        };
        let negated = w.eq_ignore_ascii_case("NOT");
        let w = if negated {
            match self.word(1) {
                Some(w) => w,
                None => return false,
            }
        } else {
            w
        };
        if !negated && one_of(w, COMPARISON_OPS) {
            self.bump(if is_operator_word(w) {
                K::Operator
            } else {
                K::Keyword
            });
            if self
                .word(0)
                .is_some_and(|w| one_of(w, &["ALL", "ANY", "SOME"]))
            {
                self.bump(K::Keyword);
            }
            if !self.sql_expr() {
                return false;
            }
        } else if !negated && w.eq_ignore_ascii_case("IS") {
            self.bump(K::Keyword);
            if self.is_word(0, "NOT") {
                self.bump(K::Keyword);
            }
            if !(self.is_word(0, "NULL") || self.is_word(0, "INITIAL")) {
                return false;
            }
            self.bump(K::Keyword);
        } else if w.eq_ignore_ascii_case("BETWEEN") {
            if negated {
                self.bump(K::Keyword);
            }
            self.bump(K::Keyword);
            if !self.sql_expr() || !self.is_word(0, "AND") {
                return false;
            }
            self.bump(K::Keyword);
            if !self.sql_expr() {
                return false;
            }
        } else if w.eq_ignore_ascii_case("LIKE") {
            if negated {
                self.bump(K::Keyword);
            }
            self.bump(K::Keyword);
            if !self.sql_expr() {
                return false;
            }
            if self.is_word(0, "ESCAPE") {
                self.bump(K::Keyword);
                if !self.sql_expr() {
                    return false;
                }
            }
        } else if w.eq_ignore_ascii_case("IN") {
            if negated {
                self.bump(K::Keyword);
            }
            self.bump(K::Keyword);
            if self.is_kind(0, L::LParen) && !self.is_word(1, "SELECT") {
                let l = self.start();
                self.bump(K::LParen);
                loop {
                    if !self.sql_expr() {
                        return false;
                    }
                    if self.is_kind(0, L::Comma) {
                        self.bump(K::Comma);
                    } else {
                        break;
                    }
                }
                if !self.is_kind(0, L::RParen) {
                    return false;
                }
                self.bump(K::RParen);
                self.complete(l, K::ArgList);
            } else if !self.sql_expr() {
                return false;
            }
        } else {
            return false;
        }
        self.complete(m, K::ComparisonExpr);
        true
    }
}
