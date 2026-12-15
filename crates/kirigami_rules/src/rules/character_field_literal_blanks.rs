//! `character_field_literal_blanks`: blanks of character field literals
//! that are ignored where the code relies on them.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "character_field_literal_blanks",
    title: "Ignored blanks in character field literals",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "A character field literal `'...'` has type c, whose trailing blanks are \
                  ignored in many places; a text string literal keeps them. `search_pattern`: \
                  a `FIND` or `REPLACE` pattern that is a literal of blanks only, `''` or \
                  `space`, which is empty. `concatenation`: a literal ending with a blank (or \
                  `space`) as an operand of `&&`, of `CONCATENATE` without `RESPECTING \
                  BLANKS`, or as the whole embedded expression of a string template. The fix \
                  writes a text string literal with the same content.",
    bad_example: "REPLACE ALL OCCURRENCES OF ' ' IN lv_text WITH ''.\nlv_text = 'Hello ' && lv_name.",
    good_example: "REPLACE ALL OCCURRENCES OF ` ` IN lv_text WITH ''.\nlv_text = `Hello ` && lv_name.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "search_pattern", description: "Check FIND and REPLACE patterns (default true)." },
        OptionDoc { name: "concatenation", description: "Check concatenations (default true)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CharacterFieldLiteralBlanks {
    pub search_pattern: bool,
    pub concatenation: bool,
}

impl Default for CharacterFieldLiteralBlanks {
    fn default() -> Self {
        CharacterFieldLiteralBlanks {
            search_pattern: true,
            concatenation: true,
        }
    }
}

const BEFORE_PATTERN: &[&str] = &["FIND", "REPLACE", "OF", "OCCURRENCE", "OCCURRENCES", "OCCURENCE", "OCCURENCES"];

/// A character field literal (one token, no text symbol) or `space`.
fn blank_operand(e: &SyntaxElement) -> Option<SyntaxToken> {
    let node = e.as_node()?;
    let tokens: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    let [token] = tokens.as_slice() else { return None };
    match node.kind() {
        K::Literal if token.kind() == K::CharLiteral => Some(token.clone()),
        K::PathExpr if token.text().eq_ignore_ascii_case("space") => Some(token.clone()),
        _ => None,
    }
}

/// The value of a character field literal, a blank for `space`.
fn content(token: &SyntaxToken) -> String {
    let text = token.text();
    if text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'') {
        text[1..text.len() - 1].replace("''", "'")
    } else {
        " ".to_string()
    }
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

/// The leaf at one end of an operand: the left one (`leftmost`) or the
/// right one, as abaplint's right-recursive `Source` puts it next to `&&`.
fn leaf(e: &SyntaxElement, leftmost: bool) -> SyntaxElement {
    let mut cur = e.clone();
    while let Some(n) = cur.as_node().filter(|n| n.kind() == K::BinaryExpr) {
        let parts = significant(n);
        let next = if leftmost { parts.first() } else { parts.last() };
        match next {
            Some(p) => cur = p.clone(),
            None => break,
        }
    }
    cur
}

impl CharacterFieldLiteralBlanks {
    fn search(&self, stmt: &Statement) -> Option<(Span, String, Option<String>)> {
        let is_find = stmt.kind() == K::FindStmt;
        if !is_find && stmt.kind() != K::ReplaceStmt {
            return None;
        }
        let parts = significant(stmt.syntax());
        let word = |e: &SyntaxElement| {
            e.as_token()
                .filter(|t| t.kind() == K::Keyword)
                .map(|t| t.text().to_ascii_uppercase())
        };
        let has = |w: &str| parts.iter().any(|e| word(e).as_deref() == Some(w));
        if !has("IN") || has("BYTE") {
            return None;
        }
        let mut pattern = None;
        for i in 1..parts.len() {
            let w = word(&parts[i]);
            if w.as_deref() == Some("IN") {
                return None;
            }
            if parts[i].as_node().is_none() {
                continue;
            }
            let before = word(&parts[i - 1]);
            match before.as_deref() {
                Some("SUBSTRING") => {
                    pattern = Some(parts[i].clone());
                    break;
                }
                Some("REGEX" | "PCRE") => return None,
                Some(b) if BEFORE_PATTERN.contains(&b) => {
                    pattern = Some(parts[i].clone());
                    break;
                }
                _ => {}
            }
        }
        let token = blank_operand(&pattern?)?;
        if !content(&token).trim().is_empty() {
            return None;
        }
        let name = if is_find { "FIND" } else { "REPLACE" };
        let effect = if has("ALL") {
            if is_find && has("TABLE") {
                "FIND ALL OCCURRENCES IN TABLE with an empty pattern is not possible".to_string()
            } else {
                format!("{name} ALL OCCURRENCES raises CX_SY_{name}_INFINITE_LOOP")
            }
        } else {
            "it is found before the first character".to_string()
        };
        let message = format!(
            "Search pattern {} is empty, blanks of character field literals are ignored, {effect}",
            token.text()
        );
        Some((token_span(&token), message, fix_text(&token)))
    }

    fn concatenation(&self, stmt: &Statement, out: &mut Vec<(Span, String, Option<String>)>) {
        let mut operands: Vec<SyntaxElement> = Vec::new();
        let node = stmt.syntax();
        // operands next to && and &&=
        for n in std::iter::once(node.clone()).chain(node.descendants().filter(|d| d.kind() == K::BinaryExpr)) {
            let parts = significant(&n);
            for (i, p) in parts.iter().enumerate() {
                let Some(op) = p.as_token() else { continue };
                if op.text() == "&&" && n.kind() == K::BinaryExpr {
                    if i > 0 {
                        operands.push(leaf(&parts[i - 1], false));
                    }
                    if let Some(next) = parts.get(i + 1) {
                        operands.push(leaf(next, true));
                    }
                } else if op.text() == "&&=" && let Some(next) = parts.get(i + 1) {
                    operands.push(leaf(next, true));
                }
            }
        }
        // embedded expressions without formatting
        for embed in node.descendants().filter(|d| d.kind() == K::TemplateEmbed) {
            let parts = significant(&embed);
            if let [one] = parts.as_slice() {
                operands.push(one.clone());
            }
        }
        // CONCATENATE without RESPECTING BLANKS
        if stmt.kind() == K::ConcatenateStmt {
            let parts = significant(node);
            let keyword = |w: &str| {
                parts
                    .iter()
                    .any(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(w)))
            };
            if !keyword("RESPECTING") && !keyword("BYTE") {
                for p in parts.iter().skip(1) {
                    if p.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("INTO")) {
                        break;
                    }
                    operands.push(p.clone());
                }
            }
        }
        let mut reported = HashSet::new();
        for operand in operands {
            let Some(token) = blank_operand(&operand) else { continue };
            let value = content(&token);
            if value.is_empty() || !value.ends_with(' ') || !reported.insert(token.text_range()) {
                continue;
            }
            let message = if token.text().starts_with('\'') {
                format!("Trailing blanks of {} are ignored here, use a text string literal", token.text())
            } else {
                format!("{} is ignored here, use ` `", token.text())
            };
            out.push((token_span(&token), message, fix_text(&token)));
        }
    }
}

fn fix_text(token: &SyntaxToken) -> Option<String> {
    let value = content(token);
    (!value.is_empty()).then(|| format!("`{}`", value.replace('`', "``")))
}

impl Rule for CharacterFieldLiteralBlanks {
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
        let mut out = Vec::new();
        for stmt in file.statements() {
            if self.search_pattern
                && let Some(f) = self.search(&stmt)
            {
                out.push(f);
            }
            if self.concatenation {
                self.concatenation(&stmt, &mut out);
            }
        }
        for (span, message, fix) in out {
            match fix {
                Some(text) => cx.report_with_fix(
                    span,
                    message,
                    Fix::safe("Use a text string literal", vec![TextEdit::replace(span, text)]),
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(CharacterFieldLiteralBlanks);
