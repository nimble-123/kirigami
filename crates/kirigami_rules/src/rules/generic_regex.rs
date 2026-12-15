//! `generic_regex`: lines matching configured regular expressions.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "generic_regex",
    title: "Generic regex",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports each match of one of the regular expressions in `regexes` \
                  (case-insensitive) in each line of every file, comments, strings and XML \
                  included. A match does not span lines.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "regexes",
        description: "The forbidden regular expressions, like `[\"TODO\", \"BREAK-POINT\"]`.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenericRegex {
    pub regexes: Vec<String>,
}

impl Rule for GenericRegex {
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
        let regexes: Vec<_> = self
            .regexes
            .iter()
            .filter_map(|p| RegexBuilder::new(p).case_insensitive(true).build().ok().map(|r| (p, r)))
            .collect();
        if regexes.is_empty() {
            return;
        }
        let text = cx.text();
        let mut out = Vec::new();
        let mut start = 0usize;
        for row in text.split('\n') {
            let line = row.strip_suffix('\r').unwrap_or(row);
            for (pattern, regex) in &regexes {
                for m in regex.find_iter(line) {
                    out.push((
                        Span::new((start + m.start()) as u32, (start + m.end()) as u32),
                        format!("Text matches forbidden regular expression \"{pattern}\""),
                    ));
                }
            }
            start += row.len() + 1;
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(GenericRegex);
