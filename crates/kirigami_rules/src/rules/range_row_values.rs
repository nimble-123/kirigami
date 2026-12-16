//! `range_row_values`: `SIGN` and `OPTION` of range rows built with `VALUE`.

use crate::calls::{arguments, called_method, signature};
use crate::flow::{plain_move, plain_target};
use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::info::ParamDirection;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static META: Meta = Meta {
    id: "range_row_values",
    title: "Range row values",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks rows of range tables (structures with exactly the components `SIGN`, \
                  `OPTION`, `LOW` and `HIGH`) built with `VALUE`: `SIGN` and `OPTION` must be given, \
                  and a literal or the built-in constant `SPACE` must be a permitted value (`SIGN` \
                  `I` or `E`, `OPTION` one of `EQ NE BT NB CP NP GT GE LT LE`, in upper case). \
                  Components in the `VALUE` header count for the rows that follow. Values from \
                  variables, other constants or expressions are not checked, nor objects with \
                  syntax errors.",
    bad_example: "TYPES ty_range TYPE RANGE OF string.\nDATA(range) = VALUE ty_range( ( sign = 'I' option = 'eq' low = `a` )\n                              ( sign = 'I' low = `b` ) ).",
    good_example: "TYPES ty_range TYPE RANGE OF string.\nDATA(range) = VALUE ty_range( ( sign = 'I' option = 'EQ' low = `a` )\n                              ( sign = 'I' option = 'EQ' low = `b` ) ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RangeRowValues {}

const RANGE_COMPONENTS: [&str; 4] = ["SIGN", "OPTION", "LOW", "HIGH"];
const SIGNS: &[&str] = &["I", "E"];
const OPTIONS: &[&str] = &["EQ", "NE", "BT", "NB", "CP", "NP", "GT", "GE", "LT", "LE"];

fn is_range_row(t: &Type) -> bool {
    match t {
        Type::Structure(s) => {
            s.components.len() == RANGE_COMPONENTS.len()
                && RANGE_COMPONENTS.iter().all(|c| s.components.iter().any(|x| x.name.eq_ignore_ascii_case(c)))
        }
        _ => false,
    }
}

fn is_value(node: &SyntaxNode) -> bool {
    node.kind() == K::ConstructorExpr && node.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE"))
}

fn inferred(node: &SyntaxNode) -> bool {
    node.children()
        .find(|c| c.kind() == K::TypeName)
        .is_some_and(|t| t.text().to_string().trim() == "#")
}

/// The component name and the value of `name = value`.
fn assignment(arg: &SyntaxNode) -> Option<(String, SyntaxNode)> {
    let name = arg.children().next()?;
    let value = arg.children().last()?;
    if name == value {
        return None;
    }
    let name: String = name
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    Some((name, value))
}

fn component(t: &Type, name: &str) -> Option<Type> {
    match t {
        Type::Structure(s) => s.components.iter().find(|c| c.name.eq_ignore_ascii_case(name)).map(|c| c.ty.clone()),
        _ => None,
    }
}

struct Checker<'a, 't, 'r> {
    ft: &'a FileTyper<'t, 'r>,
    space_declared: bool,
}

impl Checker<'_, '_, '_> {
    /// The type of a `VALUE`, as abaplint infers it: the type name, or for
    /// `#` the target of a plain assignment, an importing parameter or the
    /// component of an enclosing `VALUE`.
    fn value_type(&self, node: &SyntaxNode) -> Option<Type> {
        if !inferred(node) {
            return Some(self.ft.type_of(node));
        }
        let parent = node.parent()?;
        if let Some((target, op, source)) = plain_move(&parent)
            && op == "="
            && source == *node
        {
            return plain_target(&target).then(|| self.ft.type_of(&target));
        }
        match parent.kind() {
            K::NamedArg => {
                let outer = parent.parent()?;
                let (name, _) = assignment(&parent)?;
                if is_value(&outer) {
                    let t = self.value_type(&outer)?;
                    let row = match &t {
                        Type::Table(tt) => tt.row.clone(),
                        _ => t,
                    };
                    return component(&row, &name);
                }
                if outer.kind() == K::RowExpr {
                    let value = outer.parent().filter(is_value)?;
                    let row = match self.value_type(&value)? {
                        Type::Table(tt) => tt.row.clone(),
                        _ => return None,
                    };
                    return component(&row, &name);
                }
                if outer.kind() == K::ArgList || outer.kind() == K::ParamGroup {
                    return self.parameter_type(node);
                }
                None
            }
            K::ArgList => self.parameter_type(node),
            _ => None,
        }
    }

    fn parameter_type(&self, actual: &SyntaxNode) -> Option<Type> {
        let mut args = actual.parent()?;
        while args.kind() != K::ArgList {
            args = args.parent()?;
        }
        let path = args.parent().filter(|p| p.kind() == K::PathExpr)?;
        let (class, method) = called_method(self.ft, &path, &args)?;
        let sig = signature(self.ft, &class, &method)?;
        let (name, group, _) = arguments(&args).into_iter().find(|(_, _, v)| v == actual)?;
        if group != "EXPORTING" {
            return None;
        }
        let param = match name {
            Some(n) => sig.find(&n, ParamDirection::Importing)?,
            None => sig.default_importing()?,
        };
        Some(self.ft.decl_type(param.decl))
    }

    fn literal(source: &SyntaxNode) -> Option<String> {
        if source.kind() != K::Literal {
            return None;
        }
        let t = source
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| !t.kind().is_trivia())?;
        if !matches!(t.kind(), K::CharLiteral | K::StringLiteral) {
            return None;
        }
        let text = t.text();
        let quote = &text[..1];
        Some(text[1..text.len() - 1].replace(&format!("{quote}{quote}"), quote))
    }

    fn builtin_space(&self, source: &SyntaxNode) -> Option<String> {
        (source.kind() == K::PathExpr
            && source.text().to_string().trim().eq_ignore_ascii_case("SPACE")
            && !self.space_declared)
            .then(|| " ".to_string())
    }

    fn check_row(&self, at: &SyntaxToken, row: &HashMap<String, SyntaxNode>, out: &mut Vec<(Span, String)>) {
        for (component, allowed) in [("SIGN", SIGNS), ("OPTION", OPTIONS)] {
            let Some(source) = row.get(component) else {
                out.push((token_span(at), format!("Specification {component} is missing in the range row")));
                continue;
            };
            let value = Self::literal(source).or_else(|| self.builtin_space(source));
            if let Some(value) = value
                && !allowed.contains(&value.as_str())
                && let Some(first) = source.first_token()
            {
                out.push((
                    token_span(&first),
                    format!("\"{value}\" is not a permitted value for {component}, expected {}", allowed.join(" ")),
                ));
            }
        }
    }

    fn check(&self, value: &SyntaxNode, out: &mut Vec<(Span, String)>) {
        let Some(ty) = self.value_type(value) else { return };
        let body: Vec<SyntaxNode> = value.children().filter(|c| c.kind() != K::TypeName).collect();
        match &ty {
            Type::Table(tt) if is_range_row(&tt.row) => {
                let mut header: HashMap<String, SyntaxNode> = HashMap::new();
                for child in &body {
                    match child.kind() {
                        K::NamedArg => {
                            if let Some((n, v)) = assignment(child) {
                                header.insert(n, v);
                            }
                        }
                        K::RowExpr => {
                            let assignments: Vec<_> = child.children().filter(|c| c.kind() == K::NamedArg).collect();
                            if assignments.is_empty() {
                                continue;
                            }
                            let mut row = header.clone();
                            for a in &assignments {
                                if let Some((n, v)) = assignment(a) {
                                    row.insert(n, v);
                                }
                            }
                            if let Some(first) = child.first_token() {
                                self.check_row(&first, &row, out);
                            }
                        }
                        _ => {}
                    }
                }
            }
            t if is_range_row(t) => {
                let base = value
                    .children_with_tokens()
                    .any(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("BASE")));
                let assignments: Vec<_> = body.iter().filter(|c| c.kind() == K::NamedArg).collect();
                if base || assignments.is_empty() {
                    return;
                }
                let mut row = HashMap::new();
                for a in &assignments {
                    if let Some((n, v)) = assignment(a) {
                        row.insert(n, v);
                    }
                }
                if let Some(first) = assignments[0].first_token() {
                    self.check_row(&first, &row, out);
                }
            }
            _ => {}
        }
    }
}

impl Rule for RangeRowValues {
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
        let root = file.syntax();
        if !root.descendants().any(|n| is_value(&n)) {
            return;
        }
        if crate::unused::View::new(cx.registry, cx.file.id).has_syntax_errors() {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        let space_declared = info.symbols.decls.iter().any(|d| d.name.eq_ignore_ascii_case("SPACE"));
        let found = with_file_typer(cx, file, |ft| {
            let c = Checker { ft, space_declared };
            let mut out = Vec::new();
            for v in root.descendants().filter(is_value) {
                c.check(&v, &mut out);
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(RangeRowValues);
