//! `final_newline`: ABAP and XML files end with exactly one newline.

use crate::util::is_abap_or_xml_file;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "final_newline",
    title: "Final newline",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks that ABAP and XML files end with exactly one newline.",
    bad_example: "WRITE 'hello'.",
    good_example: "WRITE 'hello'.\n",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FinalNewline {}

impl Rule for FinalNewline {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            files: true,
            ..Interests::NONE
        }
    }

    fn check_file(&self, cx: &mut Context<'_>) {
        if !is_abap_or_xml_file(cx) || matches!(cx.file.source, crate::Source::Unreadable(_)) {
            return;
        }
        let text = cx.text();
        let end = text.len() as u32;
        if !text.ends_with('\n') {
            cx.report_with_fix(
                Span::empty(end),
                "Add newline at end of file",
                Fix::safe("Add a newline", vec![TextEdit::insert(end, "\n")]),
            );
            return;
        }
        let body = text.trim_end_matches('\n');
        // only newlines: abaplint finds no row with text
        if body.is_empty() || body.len() + 1 == text.len() {
            return;
        }
        let start = body.len() as u32 + 1;
        cx.report_with_fix(
            Span::empty(start),
            "Remove empty lines at end of file",
            Fix::safe("Remove the empty lines", vec![TextEdit::delete(Span::new(start, end))]),
        );
    }
}

declare_rule!(FinalNewline);
