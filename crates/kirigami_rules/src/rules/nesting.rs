//! `nesting`: blocks nested deeper than allowed.

use crate::util::{ends_loop, first_token_span, starts_loop};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "nesting",
    title: "Check nesting depth",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the first statement nested deeper than `depth` in `IF`, `CASE`, \
                  `TRY` and loops; once per file.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "depth",
        description: "The largest allowed nesting depth.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nesting {
    pub depth: i64,
}

impl Default for Nesting {
    fn default() -> Nesting {
        Nesting { depth: 5 }
    }
}

impl Rule for Nesting {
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
        let mut depth: i64 = 0;
        for stmt in file.statements() {
            let kind = stmt.kind();
            if matches!(kind, K::IfStmt | K::CaseStmt | K::TryStmt) || starts_loop(&stmt) {
                depth += 1;
            } else if matches!(kind, K::EndIfStmt | K::EndCaseStmt | K::EndTryStmt)
                || ends_loop(&stmt)
            {
                depth -= 1;
            }
            if depth > self.depth {
                let start = first_token_span(&stmt).start;
                cx.report(
                    Span::new(start, start),
                    format!("Reduce nesting depth to max {}", self.depth),
                );
                break;
            }
        }
    }
}

declare_rule!(Nesting);
