//! `newline_between_methods`: blank lines between method implementations.

use crate::util::statement_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "newline_between_methods",
    title: "New line between methods",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks the blank lines after each `ENDMETHOD` that is not followed by \
                  `ENDCLASS`: with `logic = \"less\"` fewer than `count` and at least one, \
                  with `\"exact\"` exactly `count`.",
    bad_example: "ENDMETHOD.\nMETHOD a.",
    good_example: "ENDMETHOD.\n\nMETHOD a.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "count",
            description: "The number of blank lines, see `logic` (default 3).",
        },
        OptionDoc {
            name: "logic",
            description: "`less`: fewer than `count` and at least one; `exact`: exactly `count` (default less).",
        },
    ],
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Logic {
    Exact,
    #[default]
    Less,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewlineBetweenMethods {
    pub count: i64,
    pub logic: Logic,
}

impl Default for NewlineBetweenMethods {
    fn default() -> NewlineBetweenMethods {
        NewlineBetweenMethods {
            count: 3,
            logic: Logic::Less,
        }
    }
}

impl crate::Rule for NewlineBetweenMethods {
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
        if self.count < 1 || (self.count == 1 && self.logic == Logic::Less) {
            return;
        }
        let count = self.count as usize;
        let text = cx.text();
        let rows: Vec<&str> = text.split('\n').collect();
        // the offset where each row starts
        let mut starts = Vec::with_capacity(rows.len());
        let mut at = 0;
        for r in &rows {
            starts.push(at);
            at += r.len() + 1;
        }
        let row_end = |r: usize| starts[r] + rows[r].len();
        let message = match self.logic {
            Logic::Exact => format!("Exactly {count} newlines are required in between methods"),
            Logic::Less => {
                format!("Less than {count} newlines and at least a single newline are required in between methods")
            }
        };
        for stmt in file.statements() {
            if stmt.kind() != K::EndMethodStmt {
                continue;
            }
            let span = statement_span(&stmt);
            let row = cx.file.lines.line_of(span.start);
            let next = row + 1;
            if rows.get(next).is_some_and(|r| r.to_ascii_uppercase().contains("ENDCLASS.")) {
                continue;
            }
            let mut blanks = 0;
            while rows.get(next + blanks).is_some_and(|r| r.trim().is_empty()) {
                blanks += 1;
            }
            let bad = match self.logic {
                Logic::Exact => blanks != count,
                Logic::Less => blanks >= count,
            } || blanks == 0;
            if !bad {
                continue;
            }
            let target = match self.logic {
                Logic::Exact => count,
                Logic::Less if blanks == 0 => 1,
                Logic::Less => count - 1,
            };
            let edit = if blanks < target {
                Some(TextEdit::insert(row_end(row) as u32, "\n".repeat(target - blanks)))
            } else if blanks > target {
                let from = row_end(row + target);
                let to = row_end(row + blanks);
                Some(TextEdit::delete(Span::new(from as u32, to as u32)))
            } else {
                None
            };
            match edit {
                Some(e) => cx.report_with_fix(span, message.clone(), Fix::safe("Fix the blank lines", vec![e])),
                None => cx.report(span, message.clone()),
            }
        }
    }
}

declare_rule!(NewlineBetweenMethods);
