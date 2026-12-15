//! `abapdoc_parameter_names`: ABAP Doc `@parameter` lines for parameters the
//! method does not have.

use crate::util::{StreamItem, statement_stream, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_parameter_names",
    title: "ABAP Doc parameter names",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `\"! @parameter` lines in the ABAP Doc block directly in front of \
                  `METHODS` or `CLASS-METHODS` when the method has no such parameter, and \
                  parameters documented twice. Missing `@parameter` lines are fine; a blank \
                  line or a plain comment ends the block.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! @parameter iv_bar | Bar\n    METHODS foo IMPORTING iv_foo TYPE i.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! @parameter iv_foo | Foo\n    METHODS foo IMPORTING iv_foo TYPE i.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

static PARAMETER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^"!\s*@parameter\s+!?([^\s|]+)"#).expect("valid"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocParameterNames {}

/// The parameter names of a method definition, upper case and without `!`:
/// importing, exporting and changing parameters, the returning parameter
/// and the parameters of an event handler.
fn parameters(node: &SyntaxNode) -> Vec<String> {
    let name = |t: &SyntaxToken| t.text().trim_start_matches('!').to_ascii_uppercase();
    let mut out = Vec::new();
    let mut returning = 0;
    for e in node.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Node(n) if n.kind() == K::Parameter => {
                if let Some(t) = n.children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Ident)
                {
                    out.push(name(&t));
                }
            }
            rowan::NodeOrToken::Token(t) => {
                let upper = t.text().to_ascii_uppercase();
                returning = match (returning, upper.as_str()) {
                    (_, "RETURNING") => 1,
                    (1, "VALUE") => 2,
                    (2, "(") => 3,
                    (3, _) if t.kind() == K::Ident => {
                        out.push(name(&t));
                        0
                    }
                    (_, _) if t.kind().is_trivia() => returning,
                    _ => 0,
                };
            }
            _ => returning = 0,
        }
    }
    out
}

impl Rule for AbapdocParameterNames {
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
        let row = |t: &SyntaxToken| lines.line_of(t.text_range().start().into());
        let items = statement_stream(file.syntax());
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let StreamItem::Statement(def) = item else { continue };
            if !matches!(def.kind(), K::MethodsStmt | K::ClassMethodsStmt) {
                continue;
            }
            let Some(name) = def.children().find(|n| n.kind() == K::Name) else { continue };
            let Some(stmt) = Statement::cast(def.clone()) else { continue };
            let name_start = name.text_range().start();
            let tokens = stmt.tokens();
            let colon = def.parent().filter(|p| p.kind() == K::ChainStmt).and_then(|p| {
                p.children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Colon)
            });
            let mut abapdoc: Vec<&SyntaxToken> = Vec::new();
            let mut next_row: Option<usize> = None;
            for item in items[..i].iter().rev() {
                let StreamItem::Comment(comment) = item else { break };
                let start = comment.text_range().start();
                if start > name_start {
                    continue; // inside the statement, after the method name
                }
                if next_row.is_none() {
                    next_row = tokens.iter().find(|t| t.text_range().start() > start).map(row);
                }
                let is_doc = comment.text().starts_with("\"!")
                    && colon.as_ref().is_none_or(|c| start > c.text_range().start());
                if !is_doc || Some(row(comment) + 1) != next_row {
                    break;
                }
                abapdoc.insert(0, comment);
                next_row = Some(row(comment));
            }
            if abapdoc.is_empty() {
                continue;
            }
            let parameters = parameters(def);
            let method = name.text().to_string();
            let mut documented = HashSet::new();
            for comment in abapdoc {
                let Some(m) = PARAMETER.captures(comment.text()).and_then(|c| c.get(1)) else { continue };
                let parameter = m.as_str().to_ascii_uppercase();
                let message = if !parameters.contains(&parameter) {
                    Some(format!(
                        "ABAP Doc parameter \"{}\" is not a parameter of method {method}",
                        m.as_str()
                    ))
                } else if documented.contains(&parameter) {
                    Some(format!("ABAP Doc parameter \"{}\" documented more than once", m.as_str()))
                } else {
                    None
                };
                documented.insert(parameter);
                if let Some(message) = message {
                    out.push((token_span(comment), message));
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(AbapdocParameterNames);
