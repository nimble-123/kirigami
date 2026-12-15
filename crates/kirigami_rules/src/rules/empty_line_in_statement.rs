//! `empty_line_in_statement`: blank lines inside a statement.

use crate::util::{green_tokens, has_syntax_errors};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "empty_line_in_statement",
    title: "Find empty lines in statements",
    group: Group::Styleguide,
    tags: &[Tag::Quickfix, Tag::Whitespace, Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports blank lines inside a statement, at the token after them. The fix \
                  deletes the blank lines. Files with native SQL are skipped.",
    bad_example: "WRITE\n\nhello.",
    good_example: "WRITE hello.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_chained",
        description: "Allow blank lines after the commas of a chained statement.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EmptyLineInStatement {
    pub allow_chained: bool,
}

impl Rule for EmptyLineInStatement {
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
        if has_syntax_errors(cx) || file.statements().any(|s| s.kind() == K::ExecSqlStmt) {
            return;
        }
        let lines = cx.file.lines;
        let mut tokens: Vec<(K, u32, u32, K)> = Vec::new();
        green_tokens(file.syntax(), |t| {
            if !matches!(t.kind, K::Whitespace | K::Newline) {
                tokens.push((t.kind, t.start, t.start + t.text.len() as u32, t.parent));
            }
        });
        // native SQL and SQLScript (AMDP) are no ABAP; abaplint skips such files
        if tokens
            .iter()
            .any(|&(kind, _, _, parent)| kind == K::Opaque && parent != K::DefineBlock)
        {
            return;
        }
        let mut prev: Option<u32> = None;
        let mut out = Vec::new();
        for (kind, start, end, _) in tokens {
            if kind == K::Opaque {
                // a macro body: its statements end with periods
                prev = None;
                continue;
            }
            let row = lines.line_of(start) as u32 + 1;
            if prev.is_none() && kind.is_comment() {
                continue;
            }
            let p = *prev.get_or_insert(row);
            if row >= p + 2 {
                let from = lines.line_range(p as usize).start as u32;
                out.push((Span::new(start, end), from));
            }
            prev = match kind {
                K::Period => None,
                K::Comma if self.allow_chained => None,
                _ => Some(row),
            };
        }
        for (span, from) in out {
            let fix = Fix::safe(
                "Remove empty lines",
                vec![TextEdit::delete(Span::new(from, span.start))],
            );
            cx.report_with_fix(span, "Remove empty line in statement", fix);
        }
    }
}

declare_rule!(EmptyLineInStatement);
