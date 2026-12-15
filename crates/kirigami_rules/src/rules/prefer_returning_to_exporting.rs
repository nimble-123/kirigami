//! `prefer_returning_to_exporting`: one `EXPORTING` parameter where
//! `RETURNING` would do.

use crate::util::{concat_node, direct_keyword, has_syntax_errors, node_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_returning_to_exporting",
    title: "Prefer RETURNING to EXPORTING",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports method definitions with exactly one `EXPORTING` parameter and no \
                  `CHANGING` or `RETURNING`, unless the parameter has a generic type that \
                  `RETURNING` does not allow.",
    bad_example: "METHODS test EXPORTING ev_foo TYPE i.",
    good_example: "METHODS test RETURNING VALUE(rv_foo) TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferReturningToExporting {}

const GENERIC: &[&str] = &[
    "TYPE ANY", "TYPE ANY TABLE", "TYPE C", "TYPE CLIKE", "TYPE CSEQUENCE", "TYPE DATA",
    "TYPE DECFLOAT", "TYPE HASHED TABLE", "TYPE INDEX TABLE", "TYPE N", "TYPE NUMERIC",
    "TYPE OBJECT", "TYPE P", "TYPE SIMPLE", "TYPE SORTED TABLE", "TYPE STANDARD TABLE",
    "TYPE TABLE", "TYPE X", "TYPE XSEQUENCE",
];

const SECTIONS: &[&str] = &["IMPORTING", "EXPORTING", "CHANGING", "RETURNING", "RAISING", "EXCEPTIONS"];

impl Rule for PreferReturningToExporting {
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
        for stmt in file.statements() {
            if !matches!(stmt.kind(), K::MethodsStmt | K::ClassMethodsStmt) {
                continue;
            }
            let node = stmt.syntax();
            if direct_keyword(node, "CHANGING").is_some() || direct_keyword(node, "RETURNING").is_some() {
                continue;
            }
            let mut section = String::new();
            let mut params = Vec::new();
            for e in node.children_with_tokens() {
                match e {
                    rowan::NodeOrToken::Token(t)
                        if t.kind() == K::Keyword
                            && SECTIONS.iter().any(|w| t.text().eq_ignore_ascii_case(w)) =>
                    {
                        section = t.text().to_ascii_uppercase();
                    }
                    rowan::NodeOrToken::Node(n) if n.kind() == K::Parameter && section == "EXPORTING" => {
                        params.push(n);
                    }
                    _ => {}
                }
            }
            if section.is_empty() || params.len() != 1 {
                continue;
            }
            let concat = concat_node(&params[0]).to_ascii_uppercase();
            if GENERIC.iter().any(|g| concat.ends_with(g)) {
                continue;
            }
            let start = node_span(&params[0]).start;
            let first = params[0].first_token().map_or(Span::empty(start), |t| crate::util::token_span(&t));
            cx.report(first, "Prefer RETURNING to EXPORTING");
        }
    }
}

declare_rule!(PreferReturningToExporting);
