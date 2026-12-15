//! `empty_statement`: a period that ends no statement (`WRITE a..`).

use crate::util::{node_span, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "empty_statement",
    title: "Remove empty statement",
    group: Group::Other,
    tags: &[Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports empty statements, that is a single period. The fix deletes it \
                  together with the space before it.",
    bad_example: "WRITE 'hello world'..",
    good_example: "WRITE 'hello world'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EmptyStatement {}

impl Rule for EmptyStatement {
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
        let mut previous_end = 0;
        for stmt in file.statements() {
            let span = node_span(stmt.syntax());
            if stmt.kind() == K::EmptyStmt {
                let fix = Fix::safe(
                    "Remove empty statement",
                    vec![TextEdit::delete(Span::new(previous_end, span.end))],
                );
                cx.report_with_fix(span, "Remove empty statement", fix);
            }
            previous_end = statement_span(&stmt).end.max(span.end);
        }
    }
}

declare_rule!(EmptyStatement);
