//! `prefer_xsdbool`: `xsdbool( )` instead of `boolc( )`.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_xsdbool",
    title: "Prefer xsdbool over boolc",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `boolc( )`, which returns a string; `xsdbool( )` returns \
                  `abap_bool`. The fix renames the call.",
    bad_example: "DATA(sdf) = boolc( 1 = 2 ).",
    good_example: "DATA(sdf) = xsdbool( 1 = 2 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferXsdbool {}

impl Rule for PreferXsdbool {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        for path in file.syntax().descendants().filter(|n| n.kind() == K::PathExpr) {
            let mut children = path.children_with_tokens().filter(|e| !e.kind().is_trivia());
            let (Some(first), Some(second)) = (children.next(), children.next()) else {
                continue;
            };
            let Some(name) = first.into_token().filter(|t| t.kind() == K::Ident) else {
                continue;
            };
            if !name.text().eq_ignore_ascii_case("boolc")
                || second.kind() != K::ArgList
                || !starts_outer_source(&path)
            {
                continue;
            }
            let span = token_span(&name);
            cx.report_with_fix(
                span,
                "Prefer xsdbool over boolc",
                Fix::safe("Use xsdbool", vec![TextEdit::replace(span, "xsdbool")]),
            );
        }
    }
}

/// Whether the call begins an operand that is not part of another one:
/// abaplint looks only at the outermost `Source` expressions of a
/// statement.
fn starts_outer_source(path: &kirigami_parser::abap::SyntaxNode) -> bool {
    let mut cur = path.clone();
    while let Some(parent) = cur.parent() {
        let kind = parent.kind();
        if kind.is_statement() {
            return true;
        }
        match kind {
            K::ComparisonExpr | K::LogicalExpr | K::NotExpr => return true,
            K::BinaryExpr => {
                let first = parent
                    .children_with_tokens()
                    .find(|e| !e.kind().is_trivia())
                    .and_then(|e| e.into_node());
                if first.as_ref() != Some(&cur) {
                    return false;
                }
            }
            K::NamedArg | K::ParamGroup => {}
            K::ArgList => {
                // the arguments of a method call statement
                return parent
                    .parent()
                    .and_then(|owner| owner.parent())
                    .is_some_and(|s| s.kind() == K::CallStmt);
            }
            _ => return false,
        }
        cur = parent;
    }
    false
}

declare_rule!(PreferXsdbool);
