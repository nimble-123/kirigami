//! `line_break_style`: LF line breaks in ABAP and XML files.

use crate::util::is_abap_or_xml_file;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "line_break_style",
    title: "Makes sure line breaks are consistent",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Enforces LF as newlines in ABAP and XML files: reports the first line that \
                  ends with a carriage return.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineBreakStyle {}

impl Rule for LineBreakStyle {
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
        if !is_abap_or_xml_file(cx) {
            return;
        }
        let Some(line) = cx.file.cr_line else {
            return;
        };
        let lines = cx.file.lines;
        let range = if (line as usize) < lines.line_count() {
            lines.line_range(line as usize)
        } else {
            let end = cx.text().len();
            end..end
        };
        cx.report(Span::new(range.start as u32, range.end as u32), "Line contains carriage return");
    }
}

declare_rule!(LineBreakStyle);
