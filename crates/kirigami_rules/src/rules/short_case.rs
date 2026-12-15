//! `short_case`: `CASE` with too few `WHEN` branches.

use crate::util::{outermost, first_token_span, has_syntax_errors};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Block, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "short_case",
    title: "Short CASE",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CASE` with at most `length` `WHEN` branches; such a `CASE` reads \
                  better as `IF`. A `CASE` with `WHEN a OR b` is not reported.",
    bad_example: "CASE moo.\nWHEN 'X'.\nENDCASE.",
    good_example: "IF moo = 'X'.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "length",
            description: "The largest number of WHEN branches that is reported.",
        },
        OptionDoc {
            name: "allow",
            description: "Operands of CASE that are not reported, as written.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShortCase {
    pub length: usize,
    pub allow: Vec<String>,
}

impl Default for ShortCase {
    fn default() -> ShortCase {
        ShortCase {
            length: 1,
            allow: Vec::new(),
        }
    }
}

impl Rule for ShortCase {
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
        if has_syntax_errors(cx) {
            return;
        }
        for block in outermost(file.syntax(), K::CaseBlock).into_iter().filter_map(Block::cast) {
            let Some(opener) = block.opener() else { continue };
            let operand = opener.tokens().get(1).map(|t| t.text().to_string());
            if operand.is_some_and(|o| self.allow.contains(&o)) {
                continue;
            }
            let whens = block.clauses().filter(|c| c.kind() == K::WhenClause).count();
            if whens > self.length {
                continue;
            }
            let has_or = block
                .syntax()
                .descendants()
                .filter_map(Statement::cast)
                .filter(|s| s.kind() == K::WhenStmt)
                .any(|s| crate::util::has_direct_keyword(&s, "OR"));
            if has_or {
                continue;
            }
            let message = format!(
                "CASE construct too short, it must have a minimum of {} WHEN branches",
                self.length + 1
            );
            cx.report(first_token_span(&opener), message);
        }
    }
}

declare_rule!(ShortCase);
