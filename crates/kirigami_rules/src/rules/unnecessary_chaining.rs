//! `unnecessary_chaining`: a colon before a single statement.

use crate::util::{global_class, is_exception_class, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, ChainStmt, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unnecessary_chaining",
    title: "Unnecessary chaining",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports a chain colon in front of a single statement; the fix removes it.",
    bad_example: "WRITE: bar.",
    good_example: "WRITE bar.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "max_issues_per_file", description: "The most findings per file; 10 if not set or below 1." },
        OptionDoc { name: "ignore_exceptions", description: "Skip global exception classes (default true)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryChaining {
    pub max_issues_per_file: Option<i64>,
    pub ignore_exceptions: bool,
}

impl Default for UnnecessaryChaining {
    fn default() -> Self {
        UnnecessaryChaining {
            max_issues_per_file: Some(10),
            ignore_exceptions: true,
        }
    }
}

impl Rule for UnnecessaryChaining {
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
        if self.ignore_exceptions
            && let Some(def) = global_class(cx)
            && is_exception_class(cx.registry, def)
        {
            return;
        }
        let max = match self.max_issues_per_file {
            Some(n) if n >= 1 => n as usize,
            _ => 10,
        };
        let mut out = Vec::new();
        for chain in file.syntax().descendants().filter_map(ChainStmt::cast) {
            if chain.parts().count() != 1 {
                continue;
            }
            let colon = chain
                .syntax()
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Colon);
            if let Some(colon) = colon {
                out.push(token_span(&colon));
                if out.len() >= max {
                    break;
                }
            }
        }
        for span in out {
            cx.report_with_fix(
                span,
                "Unnecessary chaining",
                Fix::safe("Remove the colon", vec![TextEdit::delete(span)]),
            );
        }
    }
}

declare_rule!(UnnecessaryChaining);
