//! `prefer_raise_exception_new`: `RAISE EXCEPTION NEW` instead of
//! `RAISE EXCEPTION TYPE`.

use crate::util::{concat_upper, direct_keyword, node_span, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_raise_exception_new",
    title: "Prefer RAISE EXCEPTION NEW to RAISE EXCEPTION TYPE",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `RAISE EXCEPTION TYPE` without `MESSAGE`; the fix writes \
                  `RAISE EXCEPTION NEW class( … )`.",
    bad_example: "RAISE EXCEPTION TYPE cx_generation_error\n  EXPORTING\n    previous = exception.",
    good_example: "RAISE EXCEPTION NEW cx_generation_error( previous = exception ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferRaiseExceptionNew {}

impl Rule for PreferRaiseExceptionNew {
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
            if stmt.kind() != K::RaiseExceptionStmt {
                continue;
            }
            let concat = concat_upper(&stmt);
            if concat.contains(" MESSAGE") || !concat.starts_with("RAISE EXCEPTION TYPE ") {
                continue;
            }
            let span = statement_span(&stmt);
            let message = "Prefer RAISE EXCEPTION NEW to RAISE EXCEPTION TYPE";
            let fix = (|| {
                if stmt.chain().is_some() {
                    return None;
                }
                let r#type = direct_keyword(stmt.syntax(), "TYPE")?;
                let class = stmt.syntax().children().find(|n| n.kind() == K::TypeName)?;
                let period = stmt.period()?;
                let params = stmt
                    .syntax()
                    .children()
                    .find(|n| n.kind() == K::ParamGroup)
                    .and_then(|g| {
                        let args: Vec<_> = g.children().collect();
                        let first = node_span(args.first()?).start;
                        let last = node_span(args.last()?).end;
                        Some(Span::new(first, last).text(text).to_string())
                    });
                let args = match params {
                    Some(p) => format!("( {p} )."),
                    None => "( ).".to_string(),
                };
                let class_end = node_span(&class).end;
                let end = token_span(&period).end;
                Some(Fix::safe(
                    "Use RAISE EXCEPTION NEW",
                    vec![
                        TextEdit::replace(token_span(&r#type), "NEW"),
                        TextEdit::replace(Span::new(class_end, end), args),
                    ],
                ))
            })();
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(PreferRaiseExceptionNew);
