//! `cyclomatic_complexity`: methods with too many branches.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cyclomatic_complexity",
    title: "Cyclomatic Complexity",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports methods whose cyclomatic complexity exceeds `max`: one for each \
                  `IF`, `ELSEIF`, `CASE`, `WHILE`, `LOOP`, `SELECT` loop, `CHECK`, `ASSERT`, \
                  `CATCH`, `CLEANUP` and `ENDAT`.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "max",
        description: "The highest complexity allowed (default 20).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CyclomaticComplexity {
    pub max: usize,
}

impl Default for CyclomaticComplexity {
    fn default() -> CyclomaticComplexity {
        CyclomaticComplexity { max: 20 }
    }
}

impl Rule for CyclomaticComplexity {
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
        for method in file.syntax().descendants().filter(|n| n.kind() == K::MethodBlock) {
            let count = method
                .descendants()
                .filter(|n| match n.kind() {
                    K::AssertStmt
                    | K::CheckStmt
                    | K::ElseIfStmt
                    | K::IfStmt
                    | K::WhileStmt
                    | K::CaseStmt
                    | K::CatchStmt
                    | K::CleanupStmt
                    | K::EndAtStmt
                    | K::LoopStmt => true,
                    K::SelectStmt => n.parent().is_some_and(|p| p.kind() == K::SelectBlock),
                    _ => false,
                })
                .count();
            if count <= self.max {
                continue;
            }
            let Some(stmt) = method.children().find(|n| n.kind() == K::MethodStmt).and_then(Statement::cast) else {
                continue;
            };
            let Some(first) = stmt.tokens().into_iter().next() else { continue };
            // the name with its interface: `zif_foo~run`
            let tokens = stmt.tokens();
            let mut name = tokens.get(1).map(|t| t.text().to_string()).unwrap_or_else(|| "Error!".into());
            if tokens.get(2).is_some_and(|t| t.text() == "~")
                && let Some(t) = tokens.get(3)
            {
                name = format!("{name}~{}", t.text());
            }
            let start: u32 = first.text_range().start().into();
            let range = lines.line_range(lines.line_of(start));
            let end = (range.end as u32).max(start);
            out.push((
                Span::new(start, end),
                format!("Max cyclomatic complexity reached, {count}, {name}"),
            ));
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(CyclomaticComplexity);
