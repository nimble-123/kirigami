//! `forbidden_addition`: additions the configuration forbids in a statement.

use crate::rules::forbidden_statement::{names_kind, normalize};
use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::token::TokenKind as _;
use abap_syntax::{Severity, SourceText, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "forbidden_addition",
    title: "Forbidden Addition",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Forbids additions of otherwise allowed statements, such as `PARTIALLY \
                  IMPLEMENTED` in `INTERFACES` or `IN UPDATE TASK` in `CALL FUNCTION`. Nothing \
                  is reported unless `additions` are configured. `statement` is the abaplint \
                  statement name as in `forbidden_statement` (`\"*\"` for every statement); \
                  `addition` are keywords that must follow each other in the statement, case \
                  and line breaks do not matter, identifiers and literals never match. \
                  `reason` is appended to the message; `exclude` lists regular expressions of \
                  file names the entry does not apply to. Each part of a chained statement is \
                  checked on its own.",
    bad_example: "* with additions = [{ statement = \"InterfaceDef\", addition = \"PARTIALLY IMPLEMENTED\" }]\nINTERFACES zif_foo PARTIALLY IMPLEMENTED.",
    good_example: "* with additions = [{ statement = \"InterfaceDef\", addition = \"PARTIALLY IMPLEMENTED\" }]\nINTERFACES zif_foo.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "additions",
        description: "The forbidden additions: `statement`, `addition`, optional `reason` and `exclude`.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenAddition {
    pub additions: Vec<Addition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Addition {
    pub statement: String,
    pub addition: String,
    pub reason: Option<String>,
    pub exclude: Vec<String>,
}

struct Entry {
    /// Normalized statement name, `None` for every statement.
    statement: Option<String>,
    words: Vec<String>,
    message: String,
    exclude: Vec<Regex>,
}

fn compile(a: &Addition) -> Option<Entry> {
    let name = a.statement.trim();
    let addition = a.addition.split_whitespace().collect::<Vec<_>>().join(" ");
    let src = SourceText::from_normalized(addition.clone());
    let words: Vec<String> = abap_syntax::abap::lex(&src)
        .tokens
        .iter()
        .filter(|t| !t.kind.is_trivia())
        .map(|t| t.span.text(src.text()).to_ascii_uppercase())
        .collect();
    if name.is_empty() || words.is_empty() {
        return None;
    }
    let mut message = format!("Addition \"{addition}\" is forbidden");
    if name != "*" {
        message.push_str(&format!(" in \"{name}\""));
    }
    if let Some(reason) = a.reason.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        message.push_str(&format!(": {reason}"));
    }
    let exclude = a
        .exclude
        .iter()
        .filter_map(|p| RegexBuilder::new(p).case_insensitive(true).build().ok())
        .collect();
    Some(Entry {
        statement: (name != "*").then(|| normalize(name)),
        words,
        message,
        exclude,
    })
}

/// Tokens that abaplint matches as keywords: not names and not literals.
fn is_keyword(kind: K) -> bool {
    !matches!(
        kind,
        K::Ident | K::Number | K::CharLiteral | K::StringLiteral | K::TemplateFull | K::TemplateHead | K::TemplateMiddle | K::TemplateTail
    ) && !kind.is_trivia()
}

impl Rule for ForbiddenAddition {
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
        if self.additions.is_empty() {
            return;
        }
        let entries: Vec<Entry> = self
            .additions
            .iter()
            .filter_map(compile)
            .filter(|e| !e.exclude.iter().any(|r| r.is_match(cx.file.path)))
            .collect();
        if entries.is_empty() {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            let relevant: Vec<&Entry> = entries
                .iter()
                .filter(|e| e.statement.as_deref().is_none_or(|s| names_kind(s, stmt.kind())))
                .collect();
            if relevant.is_empty() {
                continue;
            }
            let tokens = stmt.tokens();
            for e in relevant {
                let n = e.words.len();
                let mut i = 0;
                while i + n <= tokens.len() {
                    let hit = (0..n).all(|j| {
                        let t = &tokens[i + j];
                        is_keyword(t.kind()) && t.text().eq_ignore_ascii_case(&e.words[j])
                    });
                    if hit {
                        let span = Span::new(token_span(&tokens[i]).start, token_span(&tokens[i + n - 1]).end);
                        out.push((span, e.message.clone()));
                        i += n;
                    } else {
                        i += 1;
                    }
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(ForbiddenAddition);
