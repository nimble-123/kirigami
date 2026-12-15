//! `line_break_multiple_parameters`: one parameter per line in calls.

use crate::util::token_span;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "line_break_multiple_parameters",
    title: "Line break multiple parameters",
    group: Group::Styleguide,
    tags: &[Tag::Whitespace, Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports a parameter of a method call, `NEW`, `RAISE EXCEPTION` or \
                  `CREATE OBJECT` that stands on the same line as the one before it; only the \
                  parameters passed (`EXPORTING` or without keyword) count. The fix breaks the \
                  line and aligns the parameter with the first one.",
    bad_example: "method( parameter1 = value parameter2 = value ).",
    good_example: "method( parameter1 = value\n        parameter2 = value ).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "count",
        description: "How many parameters may stand on one line at the start of a list (default 1).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineBreakMultipleParameters {
    pub count: i64,
}

impl Default for LineBreakMultipleParameters {
    fn default() -> LineBreakMultipleParameters {
        LineBreakMultipleParameters { count: 1 }
    }
}

/// Whether the node holds a list of passed parameters, what abaplint
/// calls `ParameterListS`.
pub(crate) fn is_parameter_list(n: &SyntaxNode) -> bool {
    let has_args = || n.children().any(|c| c.kind() == K::NamedArg);
    match n.kind() {
        K::ArgList => has_args(),
        K::ParamGroup => n
            .first_token()
            .is_some_and(|t| t.text().eq_ignore_ascii_case("EXPORTING")),
        K::ConstructorExpr => {
            n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW")) && has_args()
        }
        _ => false,
    }
}

/// The outermost parameter lists of a file: abaplint's
/// `findAllExpressions` does not look into a match.
pub(crate) fn outer_parameter_lists(file: &SourceFile) -> impl Iterator<Item = SyntaxNode> {
    file.syntax().descendants().filter(|n| {
        is_parameter_list(n)
            && !n
                .ancestors()
                .skip(1)
                .take_while(|a| !kirigami_parser::abap::ast::Statement::can_cast(a.kind()))
                .any(|a| is_parameter_list(&a))
    })
}

impl Rule for LineBreakMultipleParameters {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let text = cx.text();
        let lines = cx.file.lines;
        for list in outer_parameter_lists(file) {
            let firsts: Vec<_> = list
                .children()
                .filter(|c| c.kind() == K::NamedArg)
                .filter_map(|c| c.first_token())
                .collect();
            if firsts.len() <= 1 {
                continue;
            }
            let indent = lines.position(token_span(&firsts[0]).start).column.saturating_sub(1);
            for i in 1..firsts.len() {
                if self.count > 0 && (i as i64) < self.count {
                    continue;
                }
                let prev = lines.line_of(token_span(&firsts[i - 1]).start);
                let span = token_span(&firsts[i]);
                if lines.line_of(span.start) != prev {
                    continue;
                }
                // replace the blanks before the parameter, so no trailing blanks stay
                let before = &text[..span.start as usize];
                let blanks = before.len() - before.trim_end_matches([' ', '\t']).len();
                let edit = TextEdit::replace(
                    Span::new(span.start - blanks as u32, span.start),
                    format!("\n{}", " ".repeat(indent as usize)),
                );
                cx.report_with_fix(
                    span,
                    META.title,
                    Fix::safe("Put the parameter on a new line", vec![edit]),
                );
            }
        }
    }
}

declare_rule!(LineBreakMultipleParameters);
