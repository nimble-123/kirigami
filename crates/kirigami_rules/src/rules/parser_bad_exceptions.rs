//! `parser_bad_exceptions`: `EXCEPTIONS` of `CALL FUNCTION` without values.

use crate::util::{direct_tokens, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use rowan::NodeOrToken;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "parser_bad_exceptions",
    title: "Parser Error, bad EXCEPTIONS in CALL FUNCTION",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports exceptions of `CALL FUNCTION` without `= value`; when some \
                  exceptions have a value and some do not, every token from `EXCEPTIONS` on.",
    bad_example: "CALL FUNCTION 'FOO' EXCEPTIONS error.",
    good_example: "CALL FUNCTION 'FOO' EXCEPTIONS error = 1.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str = "Bad EXCEPTIONS syntax in CALL FUNCTION";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParserBadExceptions {}

impl Rule for ParserBadExceptions {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }

    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        if stmt.kind() != K::CallFunctionStmt {
            return;
        }
        // the exceptions: named arguments after a direct EXCEPTIONS keyword
        let mut exceptions: Vec<SyntaxNode> = Vec::new();
        let mut in_exceptions = false;
        for e in stmt.syntax().children_with_tokens() {
            match e {
                NodeOrToken::Token(t) if t.kind() == K::Keyword || t.kind() == K::Word => {
                    in_exceptions = t.text().eq_ignore_ascii_case("EXCEPTIONS");
                }
                NodeOrToken::Node(n) if in_exceptions && n.kind() == K::NamedArg => exceptions.push(n),
                _ => {}
            }
        }
        if exceptions.is_empty() {
            return;
        }
        let has_value = |n: &SyntaxNode| direct_tokens(n).any(|t| t.text() == "=");
        let with = exceptions.iter().filter(|n| has_value(n)).count();
        if with > 0 && with < exceptions.len() {
            let tokens = stmt.tokens();
            if let Some(i) = tokens.iter().position(|t| t.text().eq_ignore_ascii_case("EXCEPTIONS")) {
                for t in &tokens[i..] {
                    cx.report(token_span(t), MESSAGE);
                }
            }
            return;
        }
        for n in exceptions.iter().filter(|n| !has_value(n)) {
            let first = n
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| !t.kind().is_trivia());
            if let Some(t) = first {
                cx.report(token_span(&t), MESSAGE);
            }
        }
    }
}

declare_rule!(ParserBadExceptions);
