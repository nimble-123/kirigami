//! `align_parameters`: the `=` of the parameters of a call in one column.

use crate::rules::keep_single_parameter_on_one_line::is_special_builtin;
use crate::util::{has_syntax_errors, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "align_parameters",
    title: "Align Parameters",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Whitespace, Tag::Styleguide, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Checks that the `=` of the parameters stand in one column, one blank after \
                  the longest name: in `CALL FUNCTION`, functional method calls, `VALUE` and \
                  `NEW`, `RAISE EXCEPTION`, `CREATE OBJECT` and `RAISE EVENT`. Lists with two \
                  parameters on one line are left alone. The fix aligns all parameters of the \
                  list.",
    bad_example: "foobar( moo = 1\n  param = 1 ).",
    good_example: "foobar( moo   = 1\n        param = 1 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AlignParameters {}

/// A parameter: the last token of its name and its `=`.
struct Param {
    left: SyntaxToken,
    eq: SyntaxToken,
}

fn param(arg: &SyntaxNode) -> Option<Param> {
    let mut left = None;
    for e in arg.children_with_tokens() {
        if e.kind() == K::Operator && e.as_token().is_some_and(|t| t.text() == "=") {
            return Some(Param {
                left: left?,
                eq: e.into_token()?,
            });
        }
        match e {
            rowan::NodeOrToken::Token(t) if !t.kind().is_trivia() => left = Some(t),
            rowan::NodeOrToken::Node(n) => left = n.last_token(),
            _ => {}
        }
    }
    None
}

fn args(n: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> {
    n.children().filter(|c| c.kind() == K::NamedArg)
}

/// The named arguments of a constructor without the definitions of a
/// `LET … IN`.
fn field_assignments(n: &SyntaxNode) -> Vec<SyntaxNode> {
    let mut in_let = false;
    let mut out = Vec::new();
    for e in n.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                if t.text().eq_ignore_ascii_case("LET") {
                    in_let = true;
                } else if t.text().eq_ignore_ascii_case("IN") {
                    in_let = false;
                }
            }
            rowan::NodeOrToken::Node(c) if c.kind() == K::NamedArg && !in_let => out.push(c),
            _ => {}
        }
    }
    out
}

fn keyword_is(n: &SyntaxNode, words: &[&str]) -> bool {
    n.first_token()
        .is_some_and(|t| words.iter().any(|w| t.text().eq_ignore_ascii_case(w)))
}

/// The parameter lists to check, as abaplint collects them.
fn candidates(root: &SyntaxNode) -> Vec<Vec<SyntaxNode>> {
    let mut out = Vec::new();
    for n in root.descendants() {
        let list: Vec<SyntaxNode> = match n.kind() {
            K::CallFunctionStmt => args(&n).collect(),
            K::ArgList if !is_special_builtin(&n) => args(&n)
                .chain(n.children().filter(|g| g.kind() == K::ParamGroup).flat_map(|g| args(&g).collect::<Vec<_>>()))
                .collect(),
            K::RaiseExceptionStmt | K::CreateObjectStmt | K::RaiseEventStmt => n
                .children()
                .filter(|g| g.kind() == K::ParamGroup && keyword_is(g, &["EXPORTING", "EXCEPTIONS"]))
                .flat_map(|g| args(&g).collect::<Vec<_>>())
                .collect(),
            K::ConstructorExpr if keyword_is(&n, &["VALUE"]) => {
                let direct = field_assignments(&n);
                if direct.len() <= 1 {
                    continue;
                }
                direct
            }
            K::RowExpr
                if n.parent().is_some_and(|p| p.kind() == K::ConstructorExpr && keyword_is(&p, &["VALUE"]))
                    || n.parent().is_some_and(|p| p.kind() != K::ConstructorExpr) =>
            {
                let direct: Vec<_> = args(&n).collect();
                if direct.len() <= 1 {
                    continue;
                }
                direct
            }
            K::ConstructorExpr if keyword_is(&n, &["NEW"]) => {
                let rows: Vec<_> = n
                    .children()
                    .filter(|r| r.kind() == K::RowExpr)
                    .flat_map(|r| args(&r).collect::<Vec<_>>())
                    .collect();
                if rows.len() >= 2 { rows } else { args(&n).collect() }
            }
            _ => continue,
        };
        if !list.is_empty() {
            out.push(list);
        }
    }
    out
}

impl Rule for AlignParameters {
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
        let lines = cx.file.lines;
        let text = cx.text();
        let column = |t: &SyntaxToken| lines.position(token_span(t).start).column;
        let row = |t: &SyntaxToken| lines.line_of(token_span(t).start);
        'candidates: for list in candidates(file.syntax()) {
            let params: Vec<Param> = list.iter().filter_map(param).collect();
            let mut expected = 0;
            let mut previous = None;
            for p in &params {
                let r = row(&p.eq);
                if previous == Some(r) {
                    continue 'candidates;
                }
                previous = Some(r);
                let end = column(&p.left) + p.left.text().chars().count() as u32 + 1;
                expected = expected.max(end);
            }
            let Some(first) = params.iter().find(|p| column(&p.eq) != expected) else {
                continue;
            };
            let edits: Vec<TextEdit> = params
                .iter()
                .filter_map(|p| {
                    let col = column(&p.eq);
                    let at = token_span(&p.eq).start;
                    if col < expected {
                        Some(TextEdit::insert(at, " ".repeat((expected - col) as usize)))
                    } else if col > expected {
                        let from = at - (col - expected);
                        // only blanks between the name and `=` go
                        text[from as usize..at as usize]
                            .bytes()
                            .all(|b| b == b' ')
                            .then(|| TextEdit::delete(Span::new(from, at)))
                    } else {
                        None
                    }
                })
                .collect();
            cx.report_with_fix(
                token_span(&first.eq),
                format!("Align parameters to column {expected}"),
                Fix::safe("Align the parameters", edits),
            );
        }
    }
}

declare_rule!(AlignParameters);
