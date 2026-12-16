//! `line_length`: lines longer than the configured maximum.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

/// The longest line an ABAP source may have.
const MAX_LINE_LENGTH: usize = 255;

static META: Meta = Meta {
    id: "line_length",
    title: "Line length",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Layout],
    severity: Severity::Warning,
    description: "Detects lines longer than the configured maximum, and lines longer than the \
                  255 characters ABAP allows. Lengths count UTF-16 code units, like abaplint. \
                  https://github.com/SAP/styleguides/blob/main/clean-abap/CleanABAP.md#stick-to-a-reasonable-line-length",
    bad_example: "DATA long_text TYPE string VALUE 'this line keeps going until it is longer than the configured maximum'.",
    good_example: "DATA long_text TYPE string.\nlong_text = 'split long expressions across multiple lines'.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "length",
            description: "Maximum line length in characters.",
        },
        OptionDoc {
            name: "max_issues_per_file",
            description: "Findings per file at most; values below 1 mean 10.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineLength {
    pub length: usize,
    pub max_issues_per_file: i64,
}

impl Default for LineLength {
    fn default() -> LineLength {
        LineLength {
            length: 120,
            max_issues_per_file: 10,
        }
    }
}

impl Rule for LineLength {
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
        let max = usize::try_from(self.max_issues_per_file)
            .ok()
            .filter(|m| *m >= 1)
            .unwrap_or(10);
        let lines = cx.file.lines;
        let mut found = 0;
        for line in 0..lines.line_count() {
            let range = lines.line_range(line);
            let len = cx.text()[range.clone()].encode_utf16().count();
            let message = if len > MAX_LINE_LENGTH {
                format!("Maximum allowed line length of {MAX_LINE_LENGTH} exceeded, currently {len}")
            } else if len > self.length {
                format!("Reduce line length to max {}, currently {len}", self.length)
            } else {
                continue;
            };
            cx.report(Span::new(range.start as u32, range.end as u32), message);
            found += 1;
            if found >= max {
                break;
            }
        }
    }
}

declare_rule!(LineLength);
