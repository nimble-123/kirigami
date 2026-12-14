//! `sequential_blank`: too many blank lines in a row.

use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sequential_blank",
    title: "Sequential blank lines",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks that code does not contain more than the configured number of blank \
                  lines in a row; the finding is on the first blank line too many. \
                  https://github.com/SAP/styleguides/blob/main/clean-abap/CleanABAP.md#add-a-single-blank-line-to-separate-things-but-not-more",
    bad_example: "WRITE 'a'.\n\n\n\n\nWRITE 'b'.",
    good_example: "WRITE 'a'.\n\nWRITE 'b'.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "lines",
        description: "This many blank lines in a row or more are reported; with 3, at most 2 \
                      are allowed.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SequentialBlank {
    pub lines: usize,
}

impl Default for SequentialBlank {
    fn default() -> SequentialBlank {
        SequentialBlank { lines: 4 }
    }
}

impl Rule for SequentialBlank {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &SourceFile, cx: &mut Context<'_>) {
        let lines = cx.file.lines;
        let text = cx.text();
        let count = lines.line_count();
        let blank = |i: usize| text[lines.line_range(i)].trim().is_empty();
        let mut blanks = 0;
        let mut i = 0;
        while i < count {
            if blank(i) {
                blanks += 1;
            } else {
                blanks = 0;
            }
            if blanks == self.lines && self.lines > 0 {
                let mut last = i;
                while last + 1 < count && blank(last + 1) {
                    last += 1;
                }
                // keep `lines - 1` blank lines: delete from this line through the
                // last blank one, with their line breaks
                let start = lines.line_range(i).start as u32;
                let end = if last + 1 < count {
                    lines.line_range(last + 1).start as u32
                } else {
                    text.len() as u32
                };
                let (start, end) = if last + 1 < count || i == 0 {
                    (start, end)
                } else {
                    // the blank lines end the file: drop the break before them
                    (start - 1, end)
                };
                let removed = last - i + 1;
                let fix = Fix::safe(
                    if removed == 1 {
                        "Remove 1 blank line".to_string()
                    } else {
                        format!("Remove {removed} blank lines")
                    },
                    vec![TextEdit::delete(Span::new(start, end))],
                );
                let at = lines.line_range(i).start as u32;
                cx.report_with_fix(Span::empty(at), "Remove sequential blank lines", fix);
                blanks = 0;
                i = last + 1;
                continue;
            }
            i += 1;
        }
    }
}

declare_rule!(SequentialBlank);
