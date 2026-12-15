//! `max_one_method_parameter_per_line`: one parameter per line in a method
//! definition.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "max_one_method_parameter_per_line",
    title: "Max one method parameter definition per line",
    group: Group::Whitespace,
    tags: &[Tag::SingleFile, Tag::Whitespace, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Keep max one method parameter description per line. The fix moves the \
                  parameter, or the section keyword before it, to a new line.",
    bad_example: "METHODS apps_scope_token\n  IMPORTING\n    body TYPE bodyapps_scope_token client_id TYPE client_id.",
    good_example: "METHODS apps_scope_token\n  IMPORTING\n    body      TYPE bodyapps_scope_token\n    client_id TYPE client_id.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaxOneMethodParameterPerLine {}

const SECTIONS: &[&str] = &["IMPORTING", "EXPORTING", "CHANGING", "RETURNING"];

fn is_section(t: &SyntaxToken) -> bool {
    SECTIONS.iter().any(|s| t.text().eq_ignore_ascii_case(s))
}

impl Rule for MaxOneMethodParameterPerLine {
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
        let row = |t: &SyntaxToken| lines.line_of(token_span(t).start);
        for stmt in file.statements() {
            if !matches!(stmt.kind(), K::MethodsStmt | K::ClassMethodsStmt) {
                continue;
            }
            let tokens = stmt.tokens();
            // event handlers name their parameters without a type
            let handler = tokens
                .windows(2)
                .any(|w| w[0].text().eq_ignore_ascii_case("FOR") && w[1].text().eq_ignore_ascii_case("EVENT"));
            if handler {
                continue;
            }
            let firsts: Vec<SyntaxToken> = stmt
                .syntax()
                .descendants()
                .filter(|n| n.kind() == K::Parameter)
                .filter_map(|n| n.first_token())
                .collect();
            for w in firsts.windows(2) {
                let (prev, p) = (&w[0], &w[1]);
                if row(prev) != row(p) {
                    continue;
                }
                let fix = (|| {
                    let index = tokens.iter().position(|t| t == p)?;
                    if index < 1 {
                        return None;
                    }
                    let mut target = index;
                    let mut indent = lines.position(token_span(&firsts[0]).start).column;
                    if is_section(&tokens[index - 1]) {
                        if index < 2 {
                            return None;
                        }
                        target = index - 1;
                        indent = lines.position(token_span(tokens.iter().find(|t| is_section(t))?).start).column;
                    }
                    let previous = &tokens[target - 1];
                    if row(previous) != row(&tokens[target]) {
                        return None;
                    }
                    let span = Span::new(token_span(previous).end, token_span(&tokens[target]).start);
                    Some(Fix::safe(
                        "Put the parameter on a new line",
                        vec![TextEdit::replace(span, format!("\n{}", " ".repeat(indent.saturating_sub(1) as usize)))],
                    ))
                })();
                let span = token_span(prev);
                match fix {
                    Some(fix) => cx.report_with_fix(span, META.title, fix),
                    None => cx.report(span, META.title),
                }
            }
        }
    }
}

declare_rule!(MaxOneMethodParameterPerLine);
