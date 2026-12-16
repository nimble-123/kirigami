//! `redundant_conversion`: `CONV` of an operand that already has the type.

use crate::flow::{identical_types, object_supported, plain_move, plain_target};
use crate::rules::prefer_inline::literal_type;
use crate::rules::single_use_expression_temp::builtin_call;
use crate::util::{node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::exprtype::{FileTyper, place_of, statement_of};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "redundant_conversion",
    title: "Redundant Conversion",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `CONV` expressions whose operand already has the target type of the \
                  conversion, also the result of a built-in function with a fixed result type \
                  such as `to_upper( )` or `strlen( )`, and calculations whose assignment target \
                  has the type. Objects with syntax errors are skipped. The fix removes the `CONV`.",
    bad_example: "DATA text TYPE string.\ntext = CONV string( text ).",
    good_example: "DATA text TYPE string.\ntext = text.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "assignment_target",
        description: "Also report a `CONV` that is the whole right-hand side of an assignment whose \
                      target already has the type of the conversion, the assignment converts by itself.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RedundantConversion {
    pub assignment_target: bool,
}

impl Default for RedundantConversion {
    fn default() -> Self {
        RedundantConversion {
            assignment_target: true,
        }
    }
}

/// Built-in functions that always return a string.
const STRING_RESULT: &[&str] = &[
    "BOOLC",
    "CONCAT_LINES_OF",
    "CONDENSE",
    "ESCAPE",
    "FROM_MIXED",
    "INSERT",
    "REPEAT",
    "REPLACE",
    "REVERSE",
    "SEGMENT",
    "SHIFT_LEFT",
    "SHIFT_RIGHT",
    "SUBSTRING",
    "SUBSTRING_AFTER",
    "SUBSTRING_BEFORE",
    "SUBSTRING_FROM",
    "SUBSTRING_TO",
    "TO_LOWER",
    "TO_MIXED",
    "TO_UPPER",
    "TRANSLATE",
];

/// Built-in functions that always return an `i`.
const INTEGER_RESULT: &[&str] = &[
    "CHARLEN",
    "COUNT",
    "COUNT_ANY_NOT_OF",
    "COUNT_ANY_OF",
    "DBMAXLEN",
    "DISTANCE",
    "FIND",
    "FIND_ANY_NOT_OF",
    "FIND_ANY_OF",
    "FIND_END",
    "LINES",
    "NUMOFCHAR",
    "STRLEN",
    "XSTRLEN",
];

fn non_trivia(node: &SyntaxNode) -> impl Iterator<Item = NodeOrToken<SyntaxNode, kirigami_parser::abap::SyntaxToken>> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia())
}

/// The operator tokens directly in a binary expression.
fn operators(node: &SyntaxNode) -> Vec<String> {
    non_trivia(node)
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Operator)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn is_concat(node: &SyntaxNode) -> bool {
    node.kind() == K::BinaryExpr && operators(node).iter().all(|o| o == "&&")
}

fn is_arithmetic(node: &SyntaxNode) -> bool {
    node.kind() == K::BinaryExpr && operators(node).iter().any(|o| o != "&&")
}

/// The expression in parentheses `( x )`.
fn parenthesized(node: &SyntaxNode) -> Option<SyntaxNode> {
    if !matches!(node.kind(), K::RowExpr | K::ParenExpr) {
        return None;
    }
    let mut inner = node.children();
    let first = inner.next()?;
    inner.next().is_none().then_some(first)
}

struct Checker<'a, 't, 'r> {
    ft: &'a FileTyper<'t, 'r>,
}

impl Checker<'_, '_, '_> {
    /// The type of an operand as abaplint determines it, `None` for
    /// calculations and anything it does not type.
    fn source_type(&self, node: &SyntaxNode, last: bool) -> Option<Type> {
        match node.kind() {
            K::PathExpr => {
                if let Some(args) = node.children().find(|c| c.kind() == K::ArgList) {
                    // only a call that is a whole operand chain of its own
                    if !last || !builtin_call(node, &args) {
                        return None;
                    }
                    let name = non_trivia(node).next()?.into_token()?.text().to_ascii_uppercase();
                    // a method of the class with the same name
                    if let kirigami_semantic::symbols::Context::Class(class) = &place_of(node).context
                        && self.ft.typer.method_parameters(class, &name).is_some()
                    {
                        return None;
                    }
                    if STRING_RESULT.contains(&name.as_str()) {
                        Some(Type::String)
                    } else if INTEGER_RESULT.contains(&name.as_str()) {
                        Some(Type::Integer { bytes: 4 })
                    } else {
                        None
                    }
                } else if plain_target(node) {
                    match self.ft.type_of(node) {
                        t if t.is_unknown() => None,
                        t => Some(t),
                    }
                } else {
                    None
                }
            }
            K::Literal => literal_type(node),
            K::TemplateExpr => Some(Type::String),
            K::UnaryExpr => {
                let inner = node.children().next()?;
                self.source_type(&inner, last)
            }
            K::BinaryExpr if is_concat(node) => {
                let operands: Vec<_> = node.children().collect();
                let n = operands.len();
                for (i, o) in operands.iter().enumerate() {
                    self.source_type(o, last && i + 1 == n)?;
                }
                Some(Type::String)
            }
            _ => parenthesized(node).and_then(|inner| self.source_type(&inner, true)),
        }
    }

    /// The type of the importing parameter an actual parameter is passed
    /// to: `m( x )`, `m( p = x )`, `ref->m( … )` or `class=>m( … )`.
    fn parameter_type(&self, actual: &SyntaxNode) -> Option<Type> {
        let parent = actual.parent()?;
        let (args, name) = match parent.kind() {
            K::ArgList if parent.children().count() == 1 => (parent, None),
            K::NamedArg if parent.children().last().as_ref() == Some(actual) => {
                let name = non_trivia(&parent).next()?;
                let name = match name {
                    NodeOrToken::Token(t) => t.text().to_ascii_uppercase(),
                    NodeOrToken::Node(n) => n.text().to_string().trim().to_ascii_uppercase(),
                };
                (parent.parent()?, Some(name))
            }
            _ => return None,
        };
        let path = args.parent().filter(|p| p.kind() == K::PathExpr && args.kind() == K::ArgList)?;
        let mut tokens = Vec::new();
        for e in non_trivia(&path) {
            match e {
                NodeOrToken::Token(t) => tokens.push(t),
                NodeOrToken::Node(n) if n == args => break,
                NodeOrToken::Node(_) => return None,
            }
        }
        let place = place_of(&path);
        let current = || match &place.context {
            kirigami_semantic::symbols::Context::Class(c) => Some(c.to_string()),
            _ => None,
        };
        let (class, method) = match tokens.as_slice() {
            [m] => (current()?, m.text().to_ascii_uppercase()),
            [v, sep, m] if sep.text() == "->" => match self.ft.variable(v.text(), &path) {
                Type::ObjectRef(c) => (c.to_string(), m.text().to_ascii_uppercase()),
                _ => return None,
            },
            [c, sep, m] if sep.text() == "=>" => (c.text().to_ascii_uppercase(), m.text().to_ascii_uppercase()),
            _ => return None,
        };
        let params = self.ft.typer.method_parameters(&class, &method)?;
        let mut importing = Vec::new();
        for (file, d) in &params {
            let info = self.ft.typer.registry.info(*file);
            let importing_here = info.classes.iter().flat_map(|c| c.methods.iter()).chain(info.interfaces.iter().flat_map(|i| i.methods.iter())).flat_map(|m| m.parameters.iter()).any(|p| p.name.span == d.span && p.direction == kirigami_semantic::info::ParamDirection::Importing);
            if importing_here {
                importing.push(*d);
            }
        }
        let decl = match name {
            Some(n) => importing.into_iter().find(|d| d.name.trim_start_matches('!') == n.trim_start_matches('!'))?,
            None if importing.len() == 1 => importing[0],
            None => return None,
        };
        Some(self.ft.decl_type(decl))
    }

    /// The type of a data object at the first name of a target.
    fn head_type(&self, target: &SyntaxNode) -> Option<Type> {
        if target.kind() != K::PathExpr {
            return None;
        }
        let first = non_trivia(target).next()?.into_token()?;
        (first.kind() == K::Ident).then(|| self.ft.variable(first.text(), target))
    }

    /// The body reads a data object of a generic type.
    fn generic_operand(&self, body: &SyntaxNode) -> bool {
        let generic = |t: &Type| t.is_generic() || matches!(t, Type::DataRef(r) if r.is_generic());
        std::iter::once(body.clone())
            .chain(body.descendants())
            .filter(|p| p.kind() == K::PathExpr)
            .any(|p| {
                if self.head_type(&p).is_some_and(|t| generic(&t)) {
                    return true;
                }
                plain_target(&p) && generic(&self.ft.type_of(&p))
            })
    }
}

impl Rule for RedundantConversion {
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
        if !object_supported(cx) {
            return;
        }
        let assignment_target = self.assignment_target;
        let found = with_file_typer(cx, file, |ft| {
            let c = Checker { ft };
            let mut out: Vec<(Span, Option<Vec<TextEdit>>)> = Vec::new();
            for conv in file.syntax().descendants().filter(|n| n.kind() == K::ConstructorExpr) {
                let keyword = non_trivia(&conv).next().and_then(NodeOrToken::into_token);
                if !keyword.is_some_and(|t| t.text().eq_ignore_ascii_case("CONV")) {
                    continue;
                }
                let Some(ty) = conv.children().find(|n| n.kind() == K::TypeName) else {
                    continue;
                };
                let has_let = non_trivia(&conv)
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| t.text().eq_ignore_ascii_case("LET"));
                // the operand: the expression after LET ... IN, or the only one
                let Some(body) = conv
                    .children()
                    .filter(|n| n.kind() != K::TypeName && n.kind() != K::NamedArg)
                    .last()
                else {
                    continue;
                };
                let statement = statement_of(&conv);
                let mv = conv.parent().and_then(|p| plain_move(&p));
                let whole_rhs = mv
                    .as_ref()
                    .is_some_and(|(_, op, s)| op == "=" && *s == conv)
                    && statement.as_ref().is_some_and(|s| s.kind() == K::AssignmentStmt);
                let target_ty = if ty.text().to_string().trim() == "#" {
                    match &mv {
                        Some((t, op, s)) if op == "=" && *s == conv && plain_target(t) => ft.type_of(t),
                        _ => match c.parameter_type(&conv) {
                            Some(t) => t,
                            None => continue,
                        },
                    }
                } else {
                    ft.type_of(&conv)
                };

                let operand_same = c.source_type(&body, true).is_some_and(|t| identical_types(&target_ty, &t));
                let arithmetic_same = is_arithmetic(&body)
                    && statement.as_ref().is_some_and(|s| {
                        s.kind() == K::AssignmentStmt
                            && s.children()
                                .next()
                                .and_then(|t| c.head_type(&t))
                                .is_some_and(|t| identical_types(&target_ty, &t))
                    });
                let assignment_same = assignment_target
                    && !matches!(target_ty, Type::Enum(_))
                    && !has_let
                    && whole_rhs
                    && !c.generic_operand(&body)
                    && mv
                        .as_ref()
                        .is_some_and(|(t, _, _)| plain_target(t) && identical_types(&target_ty, &ft.type_of(t)));
                if !operand_same && !arithmetic_same && !assignment_same {
                    continue;
                }

                let span = node_span(&conv);
                let fix = (!has_let).then(|| {
                    let body_span = node_span(&body);
                    let part_of_operation =
                        conv.parent().is_some_and(|p| matches!(p.kind(), K::BinaryExpr | K::UnaryExpr));
                    let keep = part_of_operation && body.kind() == K::BinaryExpr;
                    let (open, close) = if keep { ("(", ")") } else { ("", "") };
                    vec![
                        TextEdit::replace(Span::new(span.start, body_span.start), open.to_string()),
                        TextEdit::replace(Span::new(body_span.end, span.end), close.to_string()),
                    ]
                });
                out.push((span, fix));
            }
            out
        });
        for (span, fix) in found {
            let message = "Redundant CONV expression".to_string();
            match fix {
                Some(edits) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Remove the CONV".to_string(),
                        edits,
                        safe: true,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(RedundantConversion);
