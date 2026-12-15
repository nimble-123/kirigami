//! `whitespace_end`: no blanks at the end of a line.

use crate::util::is_mime_object;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "whitespace_end",
    title: "Whitespace at end of line",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks for redundant whitespace at the end of each line.",
    bad_example: "WRITE 'hello'.      ",
    good_example: "WRITE 'hello'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WhitespaceEnd {}

impl Rule for WhitespaceEnd {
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
        if cx.file.name.is_none() || is_mime_object(cx) {
            return;
        }
        let text = cx.text();
        let mut start = 0usize;
        for line in text.split('\n') {
            let end = start + line.len();
            let body = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = body.trim_end_matches(' ');
            if trimmed.len() < body.len() {
                let span = Span::new((start + trimmed.len()) as u32, end as u32);
                cx.report_with_fix(
                    span,
                    "Remove whitespace at end of line",
                    Fix::safe("Remove the whitespace", vec![TextEdit::delete(span)]),
                );
            }
            start = end + 1;
        }
    }
}

declare_rule!(WhitespaceEnd);
