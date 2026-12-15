//! `keep_single_parameter_on_one_line`: a call with one parameter on one
//! line.

use crate::rules::line_break_multiple_parameters::is_parameter_list;
use crate::util::{concat_node, node_span, node_tokens, starts_outer_source, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "keep_single_parameter_on_one_line",
    title: "Keep single parameters on one line",
    group: Group::Styleguide,
    tags: &[Tag::Whitespace, Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports a method call with a single parameter that spans several lines, \
                  when the whole statement fits on one line. Statements with a multi-line \
                  `VALUE`, a multi-line table expression, several field assignments or a \
                  template with `\\n` are left alone. The fix joins the parameter list.",
    bad_example: "call_method(\n  2 ).",
    good_example: "call_method( 2 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "length",
        description: "The longest statement, in characters, that counts as fitting on one line (default 120).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeepSingleParameterOnOneLine {
    pub length: i64,
}

impl Default for KeepSingleParameterOnOneLine {
    fn default() -> KeepSingleParameterOnOneLine {
        KeepSingleParameterOnOneLine { length: 120 }
    }
}

/// The nodes below `root` that `f` accepts and that lie in no other
/// accepted node, without leaving the statement.
fn outer(root: &SyntaxNode, f: impl Fn(&SyntaxNode) -> bool) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut walk = root.preorder();
    walk.next();
    while let Some(event) = walk.next() {
        if let rowan::WalkEvent::Enter(n) = event {
            if f(&n) {
                out.push(n);
                walk.skip_subtree();
            } else if n.kind().is_statement() {
                walk.skip_subtree();
            }
        }
    }
    out
}

/// The children of a node without trivia and without the parentheses of an
/// argument list.
fn content(list: &SyntaxNode) -> Vec<kirigami_parser::abap::SyntaxElement> {
    list.children_with_tokens()
        .filter(|e| !e.kind().is_trivia() && !matches!(e.kind(), K::LParen | K::RParen))
        .collect()
}

fn named_args(n: &SyntaxNode) -> usize {
    n.children().filter(|c| c.kind() == K::NamedArg).count()
}

/// abaplint's `isSingleParameter` on an argument list.
fn is_single(list: &SyntaxNode) -> bool {
    let content = content(list);
    let groups: Vec<_> = content
        .iter()
        .filter_map(|e| e.as_node())
        .filter(|n| n.kind() == K::ParamGroup)
        .collect();
    if !groups.is_empty() {
        if groups.len() > 1 {
            return false;
        }
        let keyword = groups[0].first_token().map(|t| t.text().to_ascii_uppercase());
        return matches!(keyword.as_deref(), Some("EXPORTING" | "IMPORTING" | "CHANGING"))
            && named_args(groups[0]) == 1;
    }
    if content.iter().any(|e| e.kind() == K::NamedArg) {
        return named_args(list) == 1;
    }
    if content.is_empty() {
        return false;
    }
    // one value: no list of several parameters in it
    outer(list, is_parameter_list).iter().all(|l| named_args(l) <= 1)
}

/// Whether the list belongs to `boolc( )`, `xsdbool( )`, `boolx( )` or
/// `bit-set( )`, which abaplint's grammar knows without a parameter list.
pub(crate) fn is_special_builtin(list: &SyntaxNode) -> bool {
    let before: Vec<_> = list
        .siblings_with_tokens(rowan::Direction::Prev)
        .skip(1)
        .filter(|e| !e.kind().is_trivia())
        .collect();
    let text = |i: usize| before.get(i).and_then(|e| e.as_token()).map(|t| t.text().to_ascii_uppercase());
    match text(0).as_deref() {
        Some("BOOLC" | "XSDBOOL" | "BOOLX") => before.len() == 1,
        Some("SET") => text(1).as_deref() == Some("-") && text(2).as_deref() == Some("BIT"),
        _ => false,
    }
}

fn is_field_assignment(n: &SyntaxNode) -> bool {
    n.kind() == K::NamedArg
        && n.parent().is_some_and(|p| {
            p.kind() == K::RowExpr
                || (p.kind() == K::ConstructorExpr
                    && p.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE")))
        })
}

impl KeepSingleParameterOnOneLine {
    /// Whether the statement is one abaplint leaves alone.
    fn skip(&self, stmt: &Statement, cx: &Context<'_>) -> bool {
        let lines = cx.file.lines;
        let row = |offset: u32| lines.line_of(offset);
        let multi = |n: &SyntaxNode| {
            let s = node_span(n);
            row(s.start) != row(s.end.saturating_sub(1))
        };
        let span = statement_span(stmt);
        let tokens = stmt.tokens();
        let Some(first) = tokens.first() else {
            return true;
        };
        let last_start = stmt.period().map_or(span.end, |p| token_span(&p).start);
        if row(token_span(first).start) == row(last_start) {
            return true;
        }
        // worst case: one blank after each token, with the indentation
        let mut length = lines.position(token_span(first).start).column as i64;
        // abaplint's lexer keeps `zif_a~meth` together as one token
        let glued = |a: &SyntaxToken, b: &SyntaxToken| a.text_range().end() == b.text_range().start();
        for (i, t) in tokens.iter().enumerate() {
            length += t.text().len() as i64;
            let joined = tokens.get(i + 1).is_some_and(|n| {
                glued(t, n) && (n.text() == "~" || t.text() == "~")
            });
            if !joined {
                length += 1;
            }
        }
        if stmt.period().is_some() {
            length += 2;
        }
        if length > self.length {
            return true;
        }
        let root = stmt.syntax();
        let values = root.descendants().filter(|n| {
            n.kind() == K::ConstructorExpr
                && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE"))
                && starts_outer_source(n, true)
        });
        if values.into_iter().any(|n| multi(&n)) {
            return true;
        }
        if outer(root, |n| n.kind() == K::TableExpr).iter().any(multi) {
            return true;
        }
        if outer(root, is_field_assignment).len() > 1 {
            return true;
        }
        outer(root, |n| n.kind() == K::TemplateExpr)
            .iter()
            .any(|t| node_tokens(t).iter().any(|t| t.text().contains("\\n")))
    }
}

impl Rule for KeepSingleParameterOnOneLine {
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
        for stmt in file.statements() {
            if matches!(stmt.kind(), K::UnknownStmt | K::MacroCallStmt) || self.skip(&stmt, cx) {
                continue;
            }
            for list in outer(stmt.syntax(), |n| n.kind() == K::ArgList) {
                if is_special_builtin(&list) {
                    continue;
                }
                let tokens = node_tokens(&list);
                let (Some(open), Some(close)) = (tokens.first(), tokens.last()) else {
                    continue;
                };
                let (start, end) = (token_span(open), token_span(close));
                let lines = cx.file.lines;
                if !is_single(&list) || lines.line_of(start.start) == lines.line_of(end.start) {
                    continue;
                }
                let nested_ok = outer(&list, |n| n.kind() == K::ArgList)
                    .iter()
                    .all(|sub| is_single(sub) || content(sub).is_empty());
                if !nested_ok {
                    continue;
                }
                let range = Span::new(start.start, end.end);
                let has_comment = list
                    .descendants_with_tokens()
                    .any(|e| e.kind().is_comment());
                let fix = (!has_comment).then(|| {
                    Fix::safe(
                        "Join the parameter list",
                        vec![TextEdit::replace(range, concat_node(&list))],
                    )
                });
                match fix {
                    Some(fix) => cx.report_with_fix(start, "Keep single parameter on one line", fix),
                    None => cx.report(start, "Keep single parameter on one line"),
                }
            }
        }
    }
}

declare_rule!(KeepSingleParameterOnOneLine);
