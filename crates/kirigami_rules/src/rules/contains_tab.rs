//! `contains_tab`: tab characters in ABAP code.

use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "contains_tab",
    title: "Code contains tab",
    group: Group::Styleguide,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports lines with tab characters, from the first to the last tab of the \
                  line. The fix replaces each tab with `spaces` spaces.",
    bad_example: "\tWRITE 'hello'.",
    good_example: "  WRITE 'hello'.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "spaces",
        description: "The number of spaces a tab is replaced with.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ContainsTab {
    pub spaces: usize,
}

impl Default for ContainsTab {
    fn default() -> ContainsTab {
        ContainsTab { spaces: 1 }
    }
}

impl Rule for ContainsTab {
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
        let text = cx.text();
        let mut start = 0usize;
        for line in text.split('\n') {
            if let (Some(first), Some(last)) = (line.find('\t'), line.rfind('\t')) {
                let span = Span::new((start + first) as u32, (start + last + 1) as u32);
                let replacement = " ".repeat(self.spaces);
                let edits = line[first..=last]
                    .match_indices('\t')
                    .map(|(i, _)| {
                        let at = (start + first + i) as u32;
                        TextEdit::replace(Span::new(at, at + 1), replacement.clone())
                    })
                    .collect();
                cx.report_with_fix(span, "Code should not contain tabs", Fix::safe("Replace tabs", edits));
            }
            start += line.len() + 1;
        }
    }
}

declare_rule!(ContainsTab);
