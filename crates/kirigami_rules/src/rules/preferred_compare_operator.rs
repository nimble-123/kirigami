//! `preferred_compare_operator`: comparison operators that should be
//! written differently (`EQ` → `=`).

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "preferred_compare_operator",
    title: "Preferred compare operator",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports comparison operators listed in `bad_operators`, in ABAP conditions \
                  and in Open SQL. The fix writes the other form (`EQ` → `=`, `=` → `EQ`).",
    bad_example: "IF foo EQ bar.\nENDIF.",
    good_example: "IF foo = bar.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "bad_operators",
        description: "Operators that are not allowed, in upper case.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferredCompareOperator {
    pub bad_operators: Vec<String>,
}

impl Default for PreferredCompareOperator {
    fn default() -> PreferredCompareOperator {
        PreferredCompareOperator {
            bad_operators: ["EQ", "><", "NE", "GE", "GT", "LT", "LE"]
                .map(String::from)
                .to_vec(),
        }
    }
}

fn replacement(op: &str) -> Option<&'static str> {
    Some(match op {
        "EQ" => "=",
        "><" => "<>",
        "NE" => "<>",
        "GE" => ">=",
        "GT" => ">",
        "LT" => "<",
        "LE" => "<=",
        "=" => "EQ",
        "<>" => "NE",
        ">=" => "GE",
        ">" => "GT",
        "<" => "LT",
        "<=" => "LE",
        _ => return None,
    })
}

impl Rule for PreferredCompareOperator {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            nodes: &[K::ComparisonExpr],
            ..Interests::NONE
        }
    }

    fn check_node(&self, node: &SyntaxNode, cx: &mut Context<'_>) {
        let ops = node
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| matches!(t.kind(), K::Operator | K::Keyword));
        for op in ops {
            let upper = op.text().to_ascii_uppercase();
            if !self.bad_operators.iter().any(|b| b.eq_ignore_ascii_case(&upper)) {
                continue;
            }
            let message = format!("Compare operator \"{}\" not preferred", op.text());
            let span = token_span(&op);
            match replacement(&upper) {
                Some(new) => cx.report_with_fix(
                    span,
                    message,
                    Fix::safe(
                        format!("Replace {} with {new}", op.text()),
                        vec![TextEdit::replace(span, new)],
                    ),
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(PreferredCompareOperator);
