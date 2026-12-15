//! `exit_or_check`: `EXIT` and `CHECK` outside of loops.

use crate::util::{ends_loop, first_token_span, starts_loop, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "exit_or_check",
    title: "Find EXIT or CHECK outside loops",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `EXIT` and `CHECK` outside of loops: use `RETURN`, or \
                  `IF … RETURN. ENDIF.` instead of `CHECK`.",
    bad_example: "METHOD m.\n  CHECK a = 1.\nENDMETHOD.",
    good_example: "METHOD m.\n  IF a <> 1.\n    RETURN.\n  ENDIF.\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "allow_exit",
            description: "Allow `EXIT` outside of loops.",
        },
        OptionDoc {
            name: "allow_check",
            description: "Allow `CHECK` outside of loops.",
        },
    ],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExitOrCheck {
    pub allow_exit: bool,
    pub allow_check: bool,
}

impl Rule for ExitOrCheck {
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
        let text = cx.text();
        let mut depth = 0usize;
        for stmt in file.statements() {
            if starts_loop(&stmt) {
                depth += 1;
            } else if ends_loop(&stmt) {
                depth = depth.saturating_sub(1);
            } else if depth > 0 {
                continue;
            } else if !self.allow_check && stmt.kind() == K::CheckStmt {
                let span = statement_span(&stmt);
                let message = "CHECK is not allowed outside of loops";
                let fix = (stmt.chain().is_none())
                    .then(|| stmt.period())
                    .flatten()
                    .map(|period| {
                        let keyword = first_token_span(&stmt);
                        let end = u32::from(period.text_range().start());
                        let cond = Span::new(keyword.end, end).text(text).trim();
                        let column = cx.file.lines.position(span.start).column as usize - 1;
                        let indent = " ".repeat(column);
                        let replacement = format!("IF NOT {cond}.\n{indent}  RETURN.\n{indent}ENDIF.");
                        let full = Span::new(span.start, u32::from(period.text_range().end()));
                        Fix::safe("Replace with IF and RETURN", vec![TextEdit::replace(full, replacement)])
                    });
                match fix {
                    Some(f) => cx.report_with_fix(span, message, f),
                    None => cx.report(span, message),
                }
            } else if !self.allow_exit && stmt.kind() == K::ExitStmt {
                let span = statement_span(&stmt);
                let keyword = first_token_span(&stmt);
                let fix = Fix::safe("Replace with RETURN", vec![TextEdit::replace(keyword, "RETURN")]);
                cx.report_with_fix(span, "EXIT is not allowed outside of loops", fix);
            }
        }
    }
}

declare_rule!(ExitOrCheck);
