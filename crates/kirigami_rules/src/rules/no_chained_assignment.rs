//! `no_chained_assignment`: `a = b = c.`

use crate::util::{node_span, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::SyntaxElement;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_chained_assignment",
    title: "No chained assignment",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports chained assignments such as `var1 = var2 = var3.`; the fix writes \
                  one assignment per line, the last one first.",
    bad_example: "var1 = var2 = var3.",
    good_example: "var2 = var3.\nvar1 = var2.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoChainedAssignment {}

impl Rule for NoChainedAssignment {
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
        let text = cx.text();
        for stmt in file.statements() {
            if stmt.kind() != K::AssignmentStmt {
                continue;
            }
            let parts: Vec<SyntaxElement> = stmt
                .syntax()
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia() && e.kind() != K::Period)
                .collect();
            let operators = parts
                .iter()
                .filter(|e| e.kind() == K::Operator && e.as_token().is_some_and(|t| t.text() == "="))
                .count();
            if operators < 2 || parts.len() != 2 * operators + 1 {
                continue;
            }
            let span = statement_span(&stmt);
            let message = "No chained assignment";
            let simple = operators == parts.len() / 2
                && parts.iter().enumerate().all(|(i, e)| (i % 2 == 1) == (e.kind() == K::Operator));
            let fix = (simple && stmt.chain().is_none() && stmt.period().is_some()).then(|| {
                let piece = |e: &SyntaxElement| match e {
                    rowan::NodeOrToken::Node(n) => node_span(n).text(text).to_string(),
                    rowan::NodeOrToken::Token(t) => t.text().to_string(),
                };
                let line = cx.file.lines.position(span.start);
                let indent = " ".repeat(line.column as usize - 1);
                let mut lines = Vec::new();
                let mut i = parts.len() - 3;
                loop {
                    lines.push(format!("{} = {}.", piece(&parts[i]), piece(&parts[i + 2])));
                    if i < 2 {
                        break;
                    }
                    i -= 2;
                }
                let end = stmt.period().map_or(span.end, |p| u32::from(p.text_range().end()));
                Fix::safe(
                    "Split the assignment",
                    vec![TextEdit::replace(Span::new(span.start, end), lines.join(&format!("\n{indent}")))],
                )
            });
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(NoChainedAssignment);
