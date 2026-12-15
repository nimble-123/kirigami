//! `check_comments`: comments at the end of a line.

use crate::util::{OpaqueKind, opaque_tokens};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_comments",
    title: "Check Comments",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports comments at the end of a line, the last `max_issues_per_file` of \
                  a file; pseudo comments (`\"#EC`, `\"##`) are fine.",
    bad_example: "WRITE 2. \" descriptive comment",
    good_example: "\" descriptive comment\nWRITE 2.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "allow_end_of_line",
            description: "Allow comments at the end of a line.",
        },
        OptionDoc {
            name: "max_issues_per_file",
            description: "The most findings per file; 10 if not set or below 1.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckComments {
    pub allow_end_of_line: bool,
    pub max_issues_per_file: Option<i64>,
}

impl Default for CheckComments {
    fn default() -> CheckComments {
        CheckComments {
            allow_end_of_line: false,
            max_issues_per_file: Some(10),
        }
    }
}

impl Rule for CheckComments {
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
        if self.allow_end_of_line {
            return;
        }
        let max = self.max_issues_per_file.filter(|m| *m >= 1).unwrap_or(10) as usize;
        let lines = cx.file.lines;
        let mut comments: Vec<(u32, u32)> = Vec::new();
        for e in file.syntax().descendants_with_tokens() {
            let Some(t) = e.into_token() else { continue };
            let start = u32::from(t.text_range().start());
            if t.kind().is_comment() {
                comments.push((start, t.text().len() as u32));
            } else if t.kind() == K::Opaque && t.parent().is_some_and(|p| p.kind() == K::DefineBlock) {
                for (s, len, kind) in opaque_tokens(t.text()) {
                    if kind == OpaqueKind::Comment {
                        comments.push((start + s as u32, len as u32));
                    }
                }
            }
        }
        let text = cx.text();
        let mut count = 0;
        for &(start, len) in comments.iter().rev() {
            let line = lines.position(start).line as usize - 1;
            let row = lines.line_text(line).trim();
            if row.starts_with('*') || row.starts_with('"') {
                continue;
            }
            let comment = &text[start as usize..(start + len) as usize];
            if comment.starts_with("\"#EC") || comment.starts_with("\"##") {
                continue;
            }
            cx.report(
                Span::new(start, start + len),
                "Do not use end of line comments - move comment to previous row instead",
            );
            count += 1;
            if count >= max {
                break;
            }
        }
    }
}

declare_rule!(CheckComments);
