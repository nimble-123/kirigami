//! `inline_generic_source`: inline declarations and `CONV #` whose type the
//! compiler fixes from a generic type.

use crate::calls::{arguments, called_method, signature};
use crate::flow::object_supported;
use crate::util::{node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::info::ParamDirection;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "inline_generic_source",
    title: "Fixed type chosen for a generic type",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `DATA(var) = source` and `FINAL(var) = source` when the source is a \
                  parameter or field symbol typed `clike`, `csequence` or `xsequence`: the \
                  compiler fixes the type to `string` or `xstring`. Also an inline declaration at \
                  a generic `EXPORTING` parameter and `CONV #` at a generic `IMPORTING` parameter of \
                  a method call. The pragma `##TYPE` hides it. The fix names the type with `CONV`.",
    bad_example: "METHOD m. \" IMPORTING iv TYPE clike\n  DATA(lv) = iv.\nENDMETHOD.",
    good_example: "METHOD m. \" IMPORTING iv TYPE clike\n  DATA(lv) = CONV string( iv ).\nENDMETHOD.",
    pragma: Some("##TYPE"),
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InlineGenericSource {}

/// The generic type name, the fixed type name and the type for `CONV`.
fn fixed_type(t: &Type) -> Option<(&'static str, &'static str, &'static str)> {
    match t {
        Type::CLike => Some(("CLIKE", "STRING", "string")),
        Type::CSequence => Some(("CSEQUENCE", "STRING", "string")),
        Type::XSequence => Some(("XSEQUENCE", "XSTRING", "xstring")),
        _ => None,
    }
}

/// The name of `DATA(x)` or `FINAL(x)`.
fn inline_name(node: &SyntaxNode) -> Option<SyntaxToken> {
    if node.kind() != K::InlineDecl
        || !node
            .first_token()
            .is_some_and(|t| t.text().eq_ignore_ascii_case("DATA") || t.text().eq_ignore_ascii_case("FINAL"))
    {
        return None;
    }
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| t.kind() == K::Ident)
}

impl Rule for InlineGenericSource {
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
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String, Option<TextEdit>)> = Vec::new();
            for stmt in file.statements() {
                if stmt.pragmas().iter().any(|p| p.text().eq_ignore_ascii_case("##TYPE")) {
                    continue;
                }
                let node = stmt.syntax();
                // method calls
                for args in node.descendants().filter(|n| n.kind() == K::ArgList) {
                    let Some(path) = args.parent().filter(|p| p.kind() == K::PathExpr) else { continue };
                    let Some((class, method)) = called_method(ft, &path, &args) else { continue };
                    let Some(sig) = signature(ft, &class, &method) else { continue };
                    for (formal, group, value) in arguments(&args) {
                        match group.as_str() {
                            "EXPORTING" => {
                                let is_conv_infer = value.kind() == K::ConstructorExpr
                                    && value.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("CONV"));
                                let Some(infer) = value
                                    .children()
                                    .find(|c| c.kind() == K::TypeName)
                                    .filter(|t| is_conv_infer && t.text().to_string().trim() == "#")
                                else {
                                    continue;
                                };
                                let param = match &formal {
                                    Some(f) => sig.find(f, ParamDirection::Importing),
                                    None => sig.default_importing(),
                                };
                                let Some(param) = param else { continue };
                                let Some((generic, fixed, _)) = fixed_type(&ft.typer.decl_type(param.decl)) else {
                                    continue;
                                };
                                let shown = formal.clone().unwrap_or_else(|| param.name.to_ascii_lowercase());
                                out.push((
                                    node_span(&infer),
                                    format!(
                                        "The fixed type {fixed} is used for the generic type {generic} of \"{shown}\", name the type in CONV"
                                    ),
                                    None,
                                ));
                            }
                            "IMPORTING" => {
                                let Some(name) = inline_name(&value) else { continue };
                                let Some(f) = &formal else { continue };
                                let Some(param) = sig.find(f, ParamDirection::Exporting) else { continue };
                                let Some((generic, fixed, _)) = fixed_type(&ft.typer.decl_type(param.decl)) else {
                                    continue;
                                };
                                out.push((
                                    token_span(&name),
                                    format!(
                                        "The fixed type {fixed} is used for the generic type {generic} of \"{f}\", declare \"{}\" with a type",
                                        name.text()
                                    ),
                                    None,
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                // DATA(x) = source.
                if node.kind() != K::AssignmentStmt {
                    continue;
                }
                let children: Vec<_> = node.children().collect();
                let [target, source] = children.as_slice() else { continue };
                let Some(name) = inline_name(target) else { continue };
                let tokens: Vec<_> = source
                    .descendants_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| !t.kind().is_trivia())
                    .collect();
                if source.kind() != K::PathExpr || tokens.len() != 1 || tokens[0].kind() != K::Ident {
                    continue;
                }
                let Some((generic, fixed, conv)) = fixed_type(&ft.type_of(source)) else { continue };
                let operand = tokens[0].text();
                out.push((
                    token_span(&name),
                    format!(
                        "The fixed type {fixed} is used for the generic type {generic} of \"{operand}\", declare \"{}\" with a type or use CONV",
                        name.text()
                    ),
                    Some(TextEdit::replace(node_span(source), format!("CONV {conv}( {operand} )"))),
                ));
            }
            out
        });
        for (span, message, edit) in found {
            match edit {
                Some(e) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Name the type with CONV".to_string(),
                        edits: vec![e],
                        safe: true,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(InlineGenericSource);
