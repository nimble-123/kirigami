//! `pragma_style`: pragmas at the end of the statement, in one case.

use crate::rules::keyword_case::Style;
use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "pragma_style",
    title: "Pragma style",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Pragmas belong at the end of the statement and are written in one case, \
                  upper case by default. The fix changes the case.",
    bad_example: "DATA field ##NO_TEXT TYPE i.",
    good_example: "DATA field TYPE i ##NO_TEXT.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc { name: "style", description: "`upper` (default) or `lower`." }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PragmaStyle {
    pub style: Style,
}

impl Rule for PragmaStyle {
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
        let mut out = Vec::new();
        for stmt in file.statements() {
            let pragmas = stmt.pragmas();
            if pragmas.is_empty() {
                continue;
            }
            // an empty statement with a pragma
            let Some(last) = stmt.tokens().last().map(token_span) else {
                continue;
            };
            for p in pragmas {
                let span = token_span(&p);
                if last.start > span.start {
                    out.push((span, "Place pragma at end of statement", None));
                    continue;
                }
                let text = p.text();
                let (wanted, message) = match self.style {
                    Style::Upper => (text.to_uppercase(), "Upper case pragmas"),
                    Style::Lower => (text.to_lowercase(), "Lower case pragmas"),
                };
                if wanted != text {
                    out.push((span, message, Some(wanted)));
                }
            }
        }
        for (span, message, wanted) in out {
            match wanted {
                Some(text) => cx.report_with_fix(
                    span,
                    message,
                    Fix::safe("Change the case", vec![TextEdit::replace(span, text)]),
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(PragmaStyle);
