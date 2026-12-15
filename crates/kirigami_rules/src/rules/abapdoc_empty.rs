//! `abapdoc_empty`: ABAP Doc that documents nothing.

use crate::util::{StreamItem, statement_stream, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_empty",
    title: "Empty ABAP Doc",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports ABAP Doc that documents nothing: a `@parameter` without text, a \
                  block of empty `\"!` lines, and an empty `\"!` as the last line of a block. \
                  Checks ABAP Doc inside class definitions and interfaces and in front of them.",
    bad_example: "\"!\nCLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! Does something\n    \"! @parameter client |\n    \"!\n    METHODS run IMPORTING client TYPE i.\nENDCLASS.",
    good_example: "\"! Some class\nCLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! Does something\n    \"!\n    \"! @parameter client | the client\n    METHODS run IMPORTING client TYPE i.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

static PARAMETER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^@parameter\s+\S+\s*\|$").expect("valid"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocEmpty {}

const MESSAGE: &str = "Empty documentation is not allowed";

fn check_block(block: &[SyntaxToken], out: &mut Vec<(Span, String)>) {
    let texts: Vec<&str> = block.iter().map(|t| t.text()[2..].trim()).collect();
    if texts.iter().all(|t| t.is_empty()) {
        out.push((token_span(&block[0]), MESSAGE.to_string()));
        return;
    }
    for (token, text) in block.iter().zip(&texts) {
        if PARAMETER.is_match(text) {
            out.push((token_span(token), format!("{MESSAGE}, the @parameter has no text")));
        }
    }
    if texts.last().is_some_and(|t| t.is_empty()) {
        out.push((token_span(&block[block.len() - 1]), format!("{MESSAGE}, remove the empty last line")));
    }
}

impl Rule for AbapdocEmpty {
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
        let lines = cx.file.lines;
        let mut out = Vec::new();
        let mut definition = false;
        let mut block: Vec<SyntaxToken> = Vec::new();
        for item in statement_stream(file.syntax()) {
            let kind = match item {
                StreamItem::Comment(t) if t.text().starts_with("\"!") => {
                    if let Some(last) = block.last()
                        && lines.line_of(last.text_range().start().into()) + 1
                            != lines.line_of(t.text_range().start().into())
                    {
                        block.clear();
                    }
                    block.push(t);
                    continue;
                }
                StreamItem::Comment(_) => None,
                StreamItem::Statement(n) => Some(n.kind()),
            };
            let documents = matches!(kind, Some(K::ClassDefinitionStmt | K::InterfaceStmt));
            if !block.is_empty() && (definition || documents) {
                check_block(&block, &mut out);
            }
            block.clear();
            if documents {
                definition = true;
            } else if matches!(kind, Some(K::EndClassStmt | K::EndInterfaceStmt)) {
                definition = false;
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(AbapdocEmpty);
