//! `invalid_date_literal`: a literal of eight digits that is no valid date
//! where it becomes a value of type `d`.

use crate::calls::{arguments, called_method, signature};
use crate::flow::{object_supported, plain_move, plain_target};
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

static META: Meta = Meta {
    id: "invalid_date_literal",
    title: "Invalid date literal",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports a character literal of eight digits that is no valid date `yyyymmdd` \
                  where it becomes a value of type `d`: in `CONV d( … )`, in `DATA` or `CONSTANTS \
                  … TYPE d VALUE …`, and in `target = literal` with a target of type `d`. \
                  `00000000` is valid.",
    bad_example: "DATA(lv_date) = CONV d( '20240230' ).\nDATA lv_other TYPE d VALUE '20241301'.",
    good_example: "DATA(lv_date) = CONV d( '20240229' ).\nDATA lv_other TYPE d VALUE '20241231'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InvalidDateLiteral {}

/// The content of a character literal that is the whole node.
fn literal(node: &SyntaxNode) -> Option<(SyntaxToken, String)> {
    if node.kind() != K::Literal {
        return None;
    }
    let mut tokens = node
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia());
    let t = tokens.next()?;
    if tokens.next().is_some() {
        return None;
    }
    let text = t.text();
    let quote = text.chars().next()?;
    if !(quote == '\'' || quote == '`') || text.len() < 2 {
        return None;
    }
    let inner = text[1..text.len() - 1].replace(&format!("{quote}{quote}"), &quote.to_string());
    Some((t.clone(), inner))
}

fn valid_date(v: &str) -> bool {
    if v == "00000000" {
        return true;
    }
    let (Ok(year), Ok(month), Ok(day)) = (v[0..4].parse::<u32>(), v[4..6].parse::<usize>(), v[6..8].parse::<u32>()) else {
        return false;
    };
    if !(1..=12).contains(&month) || day < 1 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    day <= days[month - 1]
}

fn check(node: &SyntaxNode, ty: &Type, out: &mut Vec<(Span, String)>) {
    if !matches!(ty, Type::Date) {
        return;
    }
    let Some((token, value)) = literal(node) else { return };
    if value.len() != 8 || !value.bytes().all(|b| b.is_ascii_digit()) || valid_date(&value) {
        return;
    }
    out.push((token_span(&token), format!("\"{value}\" is no valid date (yyyymmdd)")));
}

/// The type `CONV` converts to.
fn conv_type(ft: &FileTyper<'_, '_>, conv: &SyntaxNode, ty: &SyntaxNode) -> Option<Type> {
    if ty.text().to_string().trim() != "#" {
        return Some(ft.type_of(conv));
    }
    let parent = conv.parent()?;
    if let Some((t, op, s)) = plain_move(&parent)
        && op == "="
        && s == *conv
    {
        return plain_target(&t).then(|| ft.type_of(&t));
    }
    // an actual parameter of a method call
    let args = match parent.kind() {
        K::ArgList => parent.clone(),
        K::NamedArg => parent.parent()?,
        _ => return None,
    };
    let args = if args.kind() == K::ParamGroup { args.parent()? } else { args };
    let path = args.parent().filter(|p| p.kind() == K::PathExpr && args.kind() == K::ArgList)?;
    let (class, method) = called_method(ft, &path, &args)?;
    let sig = signature(ft, &class, &method)?;
    let (formal, group, _) = arguments(&args).into_iter().find(|(_, _, v)| v == conv)?;
    let param = match (&formal, group.as_str()) {
        (Some(f), "EXPORTING") => sig.find(f, ParamDirection::Importing),
        (None, _) => sig.default_importing(),
        _ => None,
    }?;
    Some(ft.typer.decl_type(param.decl))
}

impl Rule for InvalidDateLiteral {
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
        let info = cx.registry.info(cx.file.id);
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for node in file.syntax().descendants() {
                match node.kind() {
                    K::DataStmt | K::ConstantsStmt => {
                        let Some(decl) = node.children().find(|c| c.kind() == K::Declaration) else { continue };
                        let Some(name) = decl
                            .children_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .find(|t| t.kind() == K::Ident)
                        else {
                            continue;
                        };
                        let parts: Vec<_> = decl.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                        let Some(i) = parts
                            .iter()
                            .position(|e| e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE")))
                        else {
                            continue;
                        };
                        let Some(NodeOrToken::Node(value)) = parts.get(i + 1) else { continue };
                        let span = token_span(&name);
                        let Some(d) = info.symbols.decls.iter().find(|d| d.span == span) else { continue };
                        check(value, &ft.decl_type(d), &mut out);
                    }
                    K::AssignmentStmt => {
                        let children: Vec<_> = node.children().collect();
                        if let [target, source] = children.as_slice()
                            && plain_target(target)
                        {
                            check(source, &ft.type_of(target), &mut out);
                        }
                    }
                    K::ConstructorExpr => {
                        if !node.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("CONV")) {
                            continue;
                        }
                        let Some(ty) = node.children().find(|c| c.kind() == K::TypeName) else { continue };
                        let body: Vec<_> = node.children().filter(|c| c.kind() != K::TypeName).collect();
                        let [inner] = body.as_slice() else { continue };
                        if literal(inner).is_none() {
                            continue;
                        }
                        if let Some(t) = conv_type(ft, &node, &ty) {
                            check(inner, &t, &mut out);
                        }
                    }
                    _ => {}
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(InvalidDateLiteral);
