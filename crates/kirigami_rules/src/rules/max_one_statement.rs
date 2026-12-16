//! `max_one_statement`: more than one statement on a line.

use crate::util::statement_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "max_one_statement",
    title: "Max one statement per line",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile, Tag::Layout],
    severity: Severity::Warning,
    description: "Reports the second statement on a line, once per line. Empty statements \
                  and the parts of a chained statement before its last are not counted. The \
                  fix starts a new line.",
    bad_example: "WRITE foo. WRITE bar.",
    good_example: "WRITE foo.\nWRITE bar.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaxOneStatement {}

impl Rule for MaxOneStatement {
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
        let mut prev = usize::MAX;
        let mut reported = usize::MAX;
        for stmt in file.statements() {
            if stmt.kind() == K::ExecSqlStmt {
                continue;
            }
            // a part of a chain before the last ends with a comma
            if stmt.chain().is_some() && stmt.period().is_none() {
                continue;
            }
            let start = statement_span(&stmt).start;
            let row = cx.file.lines.line_of(start);
            if prev == row && row != reported && stmt.kind() != K::EmptyStmt {
                let fix = Fix::safe("Start a new line", vec![TextEdit::insert(start, "\n")]);
                cx.report_with_fix(Span::new(start, start), "Only one statement is allowed per line", fix);
                reported = row;
            }
            prev = row;
        }
    }
}

declare_rule!(MaxOneStatement);
