//! `functional_writing`: `CALL METHOD` where a functional call would do.

use crate::util::{global_class, is_exception_class, node_span, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "functional_writing",
    title: "Use functional writing",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CALL METHOD` with a static method name; write the call \
                  functionally. With `ignore_exceptions`, the implementation of a global \
                  exception class is skipped.",
    bad_example: "CALL METHOD zcl_class=>method( ).",
    good_example: "zcl_class=>method( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "ignore_exceptions",
        description: "Skip the implementation of global exception classes.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FunctionalWriting {
    pub ignore_exceptions: bool,
}

impl Default for FunctionalWriting {
    fn default() -> FunctionalWriting {
        FunctionalWriting {
            ignore_exceptions: true,
        }
    }
}

fn fix(stmt: &Statement, cx: &Context<'_>) -> Option<Fix> {
    let text = cx.text();
    let source = stmt.syntax().children().find(|n| n.kind() == K::PathExpr)?;
    let period = stmt.period()?;
    let span = Span::new(statement_span(stmt).start, token_span(&period).end);
    let source_span = node_span(&source);
    let after = Span::new(source_span.end, token_span(&period).start);
    let has_parens = source.children().any(|n| n.kind() == K::ArgList);
    let rest = after.text(text).trim();
    let new = if has_parens {
        format!("{}{}.", source_span.text(text), rest)
    } else if rest.is_empty() {
        format!("{}( ).", source_span.text(text))
    } else {
        format!("{}( {} ).", source_span.text(text), rest)
    };
    Some(Fix::safe(
        "Use functional writing",
        vec![TextEdit::replace(span, new)],
    ))
}

impl Rule for FunctionalWriting {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let exception_class = self.ignore_exceptions
            && global_class(cx).is_some_and(|d| is_exception_class(cx.registry, d));
        let mut in_exception = false;
        for stmt in file.statements() {
            match stmt.kind() {
                K::ClassImplementationStmt if exception_class => in_exception = true,
                K::EndClassStmt => in_exception = false,
                K::CallMethodStmt if !in_exception => {
                    let source = stmt.syntax().children().find(|n| n.kind() == K::PathExpr);
                    let dynamic = source.as_ref().is_some_and(|s| {
                        s.children()
                            .any(|n| matches!(n.kind(), K::Dynamic | K::OffsetLength))
                    });
                    if dynamic {
                        continue;
                    }
                    let span = statement_span(&stmt);
                    let message = "Use functional writing style for method calls";
                    match fix(&stmt, cx) {
                        Some(f) => cx.report_with_fix(span, message, f),
                        None => cx.report(span, message),
                    }
                }
                _ => {}
            }
        }
    }
}

declare_rule!(FunctionalWriting);
