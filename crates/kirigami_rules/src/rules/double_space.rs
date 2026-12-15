//! `double_space`: a single blank after keywords, inside parentheses and
//! after the colon of a chain.

use crate::rules::keyword_case::{alone_in_type, is_keyword_like, opens_call};
use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "double_space",
    title: "Double space",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks that only a single space follows keywords (the first case of a \
                  statement without chain or pragma), the opening parenthesis of a call, \
                  precedes a closing parenthesis and follows the colon of a chain.",
    bad_example: "DATA  foo TYPE i.",
    good_example: "DATA foo TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "keywords",
            description: "Check for double space after keywords (default on).",
        },
        OptionDoc {
            name: "skip_keywords",
            description: "Keywords to skip, case insensitive (default CHANGING, EXPORTING, OTHERS).",
        },
        OptionDoc {
            name: "start_paren",
            description: "Check for double space after an opening parenthesis (default on).",
        },
        OptionDoc {
            name: "end_paren",
            description: "Check for double space before a closing parenthesis (default on).",
        },
        OptionDoc {
            name: "after_colon",
            description: "Check for double space after the colon of a chain (default on).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DoubleSpace {
    pub keywords: bool,
    #[serde(alias = "skipKeywords")]
    pub skip_keywords: Option<Vec<String>>,
    #[serde(alias = "startParen")]
    pub start_paren: bool,
    #[serde(alias = "endParen")]
    pub end_paren: bool,
    #[serde(alias = "afterColon")]
    pub after_colon: bool,
}

impl Default for DoubleSpace {
    fn default() -> DoubleSpace {
        DoubleSpace {
            keywords: true,
            skip_keywords: None,
            start_paren: true,
            end_paren: true,
            after_colon: true,
        }
    }
}

const SKIP_KEYWORDS: &[&str] = &["CHANGING", "EXPORTING", "OTHERS"];

/// Whether abaplint's grammar matches the token by a regular expression
/// (names, numbers, literals) rather than as a keyword or symbol.
fn is_regex_token(t: &SyntaxToken, tokens: &[SyntaxToken], i: usize) -> bool {
    match t.kind() {
        K::Ident => !is_keyword_like(t, tokens, i),
        K::Number | K::CharLiteral | K::StringLiteral | K::Word => true,
        K::Keyword => opens_call(t) || alone_in_type(t),
        _ => false,
    }
}

/// Whether there is only blank space, no line break, between two tokens.
fn same_line(a: &SyntaxToken, b: &SyntaxToken) -> bool {
    let mut t = a.next_token();
    while let Some(x) = t {
        if &x == b {
            return true;
        }
        if x.kind() != K::Whitespace {
            return false;
        }
        t = x.next_token();
    }
    false
}

fn gap(a: &SyntaxToken, b: &SyntaxToken) -> u32 {
    token_span(b).start - token_span(a).end
}

impl DoubleSpace {
    fn skip_keyword(&self, upper: &str) -> bool {
        match &self.skip_keywords {
            Some(list) => list.iter().any(|k| k.eq_ignore_ascii_case(upper)),
            None => SKIP_KEYWORDS.contains(&upper),
        }
    }

    /// abaplint reports the first double space after a keyword of a
    /// statement; the fix removes all of them, so one run is enough.
    fn check_keywords(&self, stmt: &Statement, tokens: &[SyntaxToken], out: &mut Vec<(Span, Vec<Span>)>) {
        let syntax = stmt.syntax();
        let chained = syntax.parent().is_some_and(|p| p.kind() == K::ChainStmt);
        let has_pragma = syntax
            .descendants_with_tokens()
            .any(|e| e.kind() == K::Pragma);
        if chained || has_pragma {
            return;
        }
        let mut found = Vec::new();
        for i in 1..tokens.len() {
            let prev = &tokens[i - 1];
            let upper = prev.text().to_ascii_uppercase();
            if is_regex_token(prev, tokens, i - 1)
                || matches!(prev.kind(), K::LParen | K::RParen)
                || self.skip_keyword(&upper)
            {
                continue;
            }
            let next = &tokens[i];
            if same_line(prev, next) && gap(prev, next) > 1 {
                found.push(Span::new(token_span(prev).end + 1, token_span(next).start));
            }
        }
        if let Some(first) = found.first() {
            out.push((*first, found.clone()));
        }
    }

    fn check_parens(&self, stmt: &Statement, tokens: &[SyntaxToken], out: &mut Vec<(Span, Vec<Span>)>) {
        let pragmas: Vec<u32> = stmt
            .syntax()
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| t.kind() == K::Pragma)
            .map(|t| token_span(&t).start)
            .collect();
        let free = |s: Span| !pragmas.iter().any(|p| *p >= s.start && *p <= s.end);
        for w in tokens.windows(2) {
            let (prev, t) = (&w[0], &w[1]);
            if !same_line(prev, t) || gap(prev, t) <= 1 {
                continue;
            }
            // `a(  b`: an opening parenthesis glued to the call
            let start_paren = prev.kind() == K::LParen
                && prev.prev_token().is_some_and(|p| !p.kind().is_trivia());
            if self.start_paren && start_paren {
                let s = Span::new(token_span(prev).end + 1, token_span(t).start);
                if free(s) {
                    out.push((s, vec![s]));
                }
            }
            if self.end_paren && !start_paren && t.kind() == K::RParen {
                let s = Span::new(token_span(prev).end + 1, token_span(t).start);
                if free(s) {
                    out.push((s, vec![s]));
                }
            }
        }
    }

    /// abaplint's check after the colon, with its quirks: a chain whose
    /// colon stands in the same column as the one before is skipped, and a
    /// chain that goes on in the next line ends the check for the file
    /// and drops what it found.
    fn check_after_colon(&self, file: &SourceFile, cx: &Context<'_>, out: &mut Vec<(Span, Vec<Span>)>) {
        let lines = cx.file.lines;
        let mut found = Vec::new();
        let mut column = None;
        for stmt in file.statements() {
            let Some(chain) = stmt.syntax().parent().filter(|p| p.kind() == K::ChainStmt) else {
                continue;
            };
            let Some(colon) = chain
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Colon)
            else {
                continue;
            };
            let at = lines.position(token_span(&colon).start);
            if column == Some(at.column) {
                continue;
            }
            column = Some(at.column);
            for t in statement_tokens(&stmt) {
                let p = lines.position(token_span(&t).start);
                if p.line != at.line {
                    return;
                }
                if p.column < at.column {
                    continue;
                }
                if p.column > at.column + 2 {
                    let s = Span::new(token_span(&colon).start + 2, token_span(&t).start);
                    found.push((s, vec![s]));
                }
                break;
            }
        }
        out.extend(found);
    }
}

/// The tokens of a statement with its period or comma, as abaplint sees
/// them.
fn statement_tokens(stmt: &Statement) -> Vec<SyntaxToken> {
    let mut tokens = stmt.tokens();
    let syntax = stmt.syntax();
    let end = syntax.last_token().into_iter().chain(
        syntax
            .next_sibling_or_token()
            .and_then(|e| e.into_token())
            .filter(|t| t.kind() == K::Comma),
    );
    for t in end {
        if matches!(t.kind(), K::Period | K::Comma) && !tokens.contains(&t) {
            tokens.push(t);
        }
    }
    tokens
}

impl Rule for DoubleSpace {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let mut spans = Vec::new();
        for stmt in file.statements() {
            if stmt.syntax().ancestors().any(|a| a.kind() == K::ExecSqlBlock) {
                continue;
            }
            let tokens = statement_tokens(&stmt);
            if self.keywords
                && !matches!(
                    stmt.kind(),
                    K::UnknownStmt
                        | K::MacroCallStmt
                        | K::MethodsStmt
                        | K::ClassMethodsStmt
                        | K::EventsStmt
                        | K::ClassEventsStmt
                )
            {
                self.check_keywords(&stmt, &tokens, &mut spans);
            }
            self.check_parens(&stmt, &tokens, &mut spans);
        }
        if self.after_colon {
            self.check_after_colon(file, cx, &mut spans);
        }
        let mut seen = std::collections::HashSet::new();
        for (span, edits) in spans {
            if seen.insert(span.start) {
                let edits = edits.into_iter().map(TextEdit::delete).collect();
                cx.report_with_fix(span, "Remove double space", Fix::safe("Remove the double space", edits));
            }
        }
    }
}

declare_rule!(DoubleSpace);
