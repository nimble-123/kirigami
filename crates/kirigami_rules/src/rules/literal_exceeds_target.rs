//! `literal_exceeds_target`: a literal that does not fit its target type.

use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::{StructureType, Type};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "literal_exceeds_target",
    title: "Literal exceeds its target",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports a character literal (`'…'`, `` `…` ``) or an integer literal that is no \
                  value of its target type, as the extended program check does. Checked: `DATA`, \
                  `CONSTANTS` and `STATICS … VALUE literal`, `target = literal`, and \
                  `VALUE #( comp = literal )` or `VALUE type( … )` for a structure and for the \
                  rows of a table. Reported: a literal longer than `c` or `n` (trailing blanks not \
                  counted), other characters than digits and blanks for `n`, a number out of range \
                  for `i`, `int2` or `int1`, and a literal that is not eight characters long for \
                  `d` or six for `t`. Objects with syntax errors are not checked.",
    bad_example: "DATA lv_flag TYPE c LENGTH 1.\nlv_flag = 'XX'.",
    good_example: "DATA lv_flag TYPE c LENGTH 1.\nlv_flag = 'X'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LiteralExceedsTarget {}

struct Literal {
    value: String,
    integer: bool,
    token: SyntaxToken,
}

fn significant(e: &SyntaxElement) -> bool {
    !e.kind().is_trivia()
}

/// The literal that is the whole of `elements`.
fn literal(elements: &[SyntaxElement]) -> Option<Literal> {
    if elements.len() != 1 {
        return None;
    }
    let token = match &elements[0] {
        NodeOrToken::Token(t) if t.kind() == K::Number => {
            return Some(Literal { value: t.text().to_string(), integer: true, token: t.clone() });
        }
        NodeOrToken::Token(_) => return None,
        NodeOrToken::Node(n) if n.kind() == K::Literal => {
            let tokens: Vec<_> = n
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .filter(|t| !t.kind().is_trivia())
                .collect();
            if tokens.len() != 1 {
                return None;
            }
            tokens[0].clone()
        }
        NodeOrToken::Node(_) => return None,
    };
    if token.kind() == K::Number {
        return Some(Literal { value: token.text().to_string(), integer: true, token });
    }
    let text = token.text();
    let quote = text.chars().next()?;
    if (quote != '\'' && quote != '`') || text.len() < 2 {
        return None;
    }
    let inner = &text[1..text.len() - 1];
    let value = inner.replace(&format!("{quote}{quote}"), &quote.to_string());
    Some(Literal { value, integer: false, token })
}

fn integer_range(bytes: u8) -> Option<(i64, i64, &'static str)> {
    match bytes {
        1 => Some((0, 255, "int1")),
        2 => Some((-32768, 32767, "int2")),
        4 => Some((-2147483648, 2147483647, "i")),
        _ => None,
    }
}

fn problem(literal: &Literal, ty: &Type) -> Option<String> {
    let value = &literal.value;
    match ty {
        Type::Char(len) => {
            let length = value.trim_end_matches(' ').chars().count() as u32;
            (!literal.integer && length > *len)
                .then(|| format!("\"{value}\" has {length} characters, longer than c LENGTH {len}"))
        }
        Type::Numc(len) => {
            if literal.integer {
                return None;
            }
            if !value.chars().all(|c| c.is_ascii_digit() || c == ' ') {
                return Some(format!("\"{value}\" is no value of n LENGTH {len}, only digits are admissible"));
            }
            let digits = value.replace(' ', "").trim_start_matches('0').chars().count() as u32;
            (digits > *len).then(|| format!("\"{value}\" has {digits} digits, longer than n LENGTH {len}"))
        }
        Type::Integer { bytes } => {
            let text = value.trim();
            let digits = text.strip_prefix('-').unwrap_or(text);
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let (min, max, name) = integer_range(*bytes)?;
            let number: f64 = text.parse().ok()?;
            (number < min as f64 || number > max as f64)
                .then(|| format!("{text} is out of range for type {name}, {min} to {max}"))
        }
        Type::Date | Type::Time => {
            let (expected, name) = if matches!(ty, Type::Date) { (8, "d (yyyymmdd)") } else { (6, "t (hhmmss)") };
            let length = value.encode_utf16().count();
            (!literal.integer && length != expected).then(|| {
                format!("\"{value}\" is no value of type {name}, it has {length} characters instead of {expected}")
            })
        }
        _ => None,
    }
}

struct Checker<'a, 't, 'r> {
    ft: &'a FileTyper<'t, 'r>,
    out: Vec<(Span, String)>,
}

impl Checker<'_, '_, '_> {
    fn check(&mut self, elements: &[SyntaxElement], ty: &Type) {
        let Some(literal) = literal(elements) else { return };
        if let Some(message) = problem(&literal, ty) {
            self.out.push((token_span(&literal.token), message));
        }
    }

    fn declaration(&mut self, info: &kirigami_semantic::info::FileInfo, decl: &SyntaxNode) {
        let elements: Vec<_> = decl.children_with_tokens().filter(significant).collect();
        let Some(name) = elements.iter().find_map(|e| e.as_token().filter(|t| t.kind() == K::Ident).cloned()) else {
            return;
        };
        let Some(i) = elements
            .iter()
            .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE")))
        else {
            return;
        };
        let value = &elements[i + 1..];
        let value: Vec<_> = value
            .iter()
            .take_while(|e| !e.as_token().is_some_and(|t| t.kind() == K::Keyword && !t.text().starts_with(['\'', '`'])))
            .cloned()
            .collect();
        let span = token_span(&name);
        let Some(d) = info.symbols.decls.iter().find(|d| d.span == span) else { return };
        let ty = self.ft.decl_type(d);
        self.check(&value, &ty);
    }

    fn assignment(&mut self, stmt: &SyntaxNode) {
        let elements: Vec<_> = stmt
            .children_with_tokens()
            .filter(significant)
            .filter(|e| e.kind() != K::Period)
            .collect();
        let equals: Vec<_> = elements
            .iter()
            .enumerate()
            .filter(|(_, e)| e.as_token().is_some_and(|t| t.kind() == K::Operator && matches!(t.text(), "=" | "?=")))
            .map(|(i, _)| i)
            .collect();
        if equals.len() != 1 || equals[0] != 1 {
            return;
        }
        let Some(target) = elements[0].as_node().filter(|n| n.kind() == K::PathExpr) else { return };
        let ty = self.ft.type_of(target);
        self.check(&elements[2..], &ty);
    }

    fn value(&mut self, ctor: &SyntaxNode, inferred: Option<Type>) {
        let ty = ctor.children().find(|c| c.kind() == K::TypeName);
        let infer = ty.as_ref().is_some_and(|t| t.text().to_string().trim() == "#");
        if ctor
            .children_with_tokens()
            .any(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("BASE")))
        {
            return;
        }
        let ty = if infer {
            match inferred {
                Some(t) => t,
                None => return,
            }
        } else {
            self.ft.type_of(ctor)
        };
        match &ty {
            Type::Structure(s) => {
                for arg in ctor.children().filter(|c| c.kind() == K::NamedArg) {
                    self.assign(&arg, s);
                }
            }
            Type::Table(t) => {
                if let Type::Structure(s) = &t.row {
                    for child in ctor.children() {
                        match child.kind() {
                            K::NamedArg => self.assign(&child, s),
                            K::RowExpr => {
                                for arg in child.children().filter(|c| c.kind() == K::NamedArg) {
                                    self.assign(&arg, s);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn assign(&mut self, arg: &SyntaxNode, s: &StructureType) {
        let elements: Vec<_> = arg.children_with_tokens().filter(significant).collect();
        let Some(name) = elements.first().and_then(|e| e.as_node().cloned()) else { return };
        let parts: Vec<_> = name.children_with_tokens().filter(significant).collect();
        if parts.len() != 1 || elements.len() < 3 {
            return;
        }
        let comp = name.text().to_string().trim().to_ascii_uppercase();
        let Some(c) = s.iter().find(|c| c.name == comp) else { return };
        self.check(&elements[2..], &c.ty);
    }
}

/// The type `VALUE #( )` infers: the target of a plain assignment.
fn inferred(ft: &FileTyper<'_, '_>, ctor: &SyntaxNode) -> Option<Type> {
    let parent = ctor.parent()?;
    if parent.kind() != K::AssignmentStmt {
        return None;
    }
    let elements: Vec<_> = parent.children_with_tokens().filter(significant).collect();
    if elements.len() < 3 || elements[2].as_node() != Some(ctor) {
        return None;
    }
    let target = elements[0].as_node().filter(|n| n.kind() == K::PathExpr)?;
    Some(ft.type_of(target))
}

impl Rule for LiteralExceedsTarget {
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
        let info = cx.registry.info(cx.file.id);
        if info.syntax_errors {
            return;
        }
        let root = file.syntax().clone();
        let found = with_file_typer(cx, file, |ft| {
            let mut checker = Checker { ft, out: Vec::new() };
            for node in root.descendants() {
                match node.kind() {
                    K::DataStmt | K::ConstantsStmt | K::StaticsStmt => {
                        for decl in node.children().filter(|c| c.kind() == K::Declaration) {
                            checker.declaration(info, &decl);
                        }
                    }
                    K::AssignmentStmt => checker.assignment(&node),
                    K::ConstructorExpr => {
                        let is_value = node
                            .children_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .find(|t| !t.kind().is_trivia())
                            .is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE"));
                        if is_value {
                            let inferred = inferred(ft, &node);
                            checker.value(&node, inferred);
                        }
                    }
                    _ => {}
                }
            }
            checker.out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(LiteralExceedsTarget);
