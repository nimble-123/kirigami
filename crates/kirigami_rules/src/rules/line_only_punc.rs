//! `line_only_punc`: a line with nothing but `.` or `).`.

use crate::util::{global_class, is_exception_class};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "line_only_punc",
    title: "Line containing only punctuation",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile, Tag::Layout],
    severity: Severity::Warning,
    description: "Reports lines that contain only `.` or `).`, optionally followed by a \
                  comment. The fix moves them to the end of the line before, unless that line \
                  is or has a comment.",
    bad_example: "zcl_class=>method(\n).",
    good_example: "zcl_class=>method( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "ignore_exceptions",
        description: "Skip global exception classes.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineOnlyPunc {
    pub ignore_exceptions: bool,
}

impl Default for LineOnlyPunc {
    fn default() -> LineOnlyPunc {
        LineOnlyPunc {
            ignore_exceptions: true,
        }
    }
}

static ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\)?\. *(".*)?$"#).expect("valid"));

impl Rule for LineOnlyPunc {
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
        if cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            match global_class(cx) {
                None => return,
                Some(d) if self.ignore_exceptions && is_exception_class(cx.registry, d) => return,
                _ => {}
            }
        }
        let lines = cx.file.lines;
        for i in 0..lines.line_count() {
            let row = lines.line_text(i);
            let content = row.trim();
            if !ONLY.is_match(content) {
                continue;
            }
            let range = lines.line_range(i);
            let column = row.find(')').unwrap_or_else(|| row.find('.').unwrap_or(0));
            let at = Span::empty((range.start + column) as u32);
            let previous = i.checked_sub(1).map(|p| (p, lines.line_text(p)));
            let fix = previous
                .filter(|(_, prev)| !prev.trim_start().starts_with('*') && !prev.contains('"'))
                .map(|(p, prev)| {
                    let content = if content.len() > 1 && !prev.ends_with(' ') {
                        format!(" {content}")
                    } else {
                        content.to_string()
                    };
                    let from = lines.line_range(p).end as u32;
                    Fix::safe(
                        "Move to the line before",
                        vec![TextEdit::replace(Span::new(from, range.end as u32), content)],
                    )
                });
            let message = "A line should not contain only \".\" or \").\"";
            match fix {
                Some(f) => cx.report_with_fix(at, message, f),
                None => cx.report(at, message),
            }
        }
    }
}

declare_rule!(LineOnlyPunc);
