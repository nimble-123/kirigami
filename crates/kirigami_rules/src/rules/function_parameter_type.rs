//! `function_parameter_type`: actual parameters of `CALL FUNCTION` that do
//! not fit the typed parameter of the function module.

use crate::assign::assignable_strict;
use crate::flow::{object_supported, plain_target};
use crate::util::{node_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::info::{FmDirection, FmParameter};
use kirigami_semantic::types::{Type, builtin};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "function_parameter_type",
    title: "Function module parameter type",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports actual parameters of `CALL FUNCTION` with a literal name of a function \
                  module in the project that do not fit the formal parameter: the call fails at \
                  runtime with `CALL_FUNCTION_CONFLICT_TYPE`. Checked are `EXPORTING`, `IMPORTING` \
                  and `CHANGING` parameters typed with a data element, structure, table type or \
                  table field of the project, or a complete built-in type, when the actual \
                  parameter is a variable, field symbol, attribute or component. Remote, update and \
                  background calls, generic formal parameters and objects with syntax errors are \
                  not checked.",
    bad_example: "\" Z_SET: IMPORTING iv_name TYPE char30\nDATA lv_name TYPE string.\nCALL FUNCTION 'Z_SET'\n  EXPORTING\n    iv_name = lv_name.",
    good_example: "\" Z_SET: IMPORTING iv_name TYPE char30\nDATA lv_name TYPE char30.\nCALL FUNCTION 'Z_SET'\n  EXPORTING\n    iv_name = lv_name.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FunctionParameterType {}

impl Rule for FunctionParameterType {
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
        let calls: Vec<_> = file.syntax().descendants().filter(|n| n.kind() == K::CallFunctionStmt).collect();
        if calls.is_empty() || !object_supported(cx) {
            return;
        }
        let registry = cx.registry;
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            let formal_type = |p: &FmParameter| -> Option<Type> {
                let name = p.ty.as_deref()?;
                let ddic = &ft.typer.ddic;
                let mut found = ddic.lookup_no_void(name);
                if found.is_none() {
                    if let Some((table, field)) = name.split_once('-') {
                        if let Some(Type::Structure(s)) = ddic.lookup_no_void(table) {
                            found = s.iter().find(|c| c.name == field).map(|c| c.ty.clone());
                        }
                    } else if !matches!(name, "C" | "N" | "X" | "P") {
                        found = builtin(name, None, None);
                    }
                }
                let t = found?;
                (!t.is_generic() && !t.contains_void() && !t.is_unknown() && !t.is_void()).then_some(t)
            };
            for call in &calls {
                let parts: Vec<_> = call.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                // CALL FUNCTION 'NAME', not DESTINATION, IN …, STARTING NEW TASK
                let words: Vec<String> = parts
                    .iter()
                    .filter_map(|e| e.as_token())
                    .filter(|t| t.kind() == K::Keyword)
                    .map(|t| t.text().to_ascii_uppercase())
                    .collect();
                if words.iter().any(|w| matches!(w.as_str(), "DESTINATION" | "IN" | "STARTING")) {
                    continue;
                }
                let Some(NodeOrToken::Node(name)) = parts.get(2) else { continue };
                if name.kind() != K::Literal {
                    continue;
                }
                let fname = name.text().to_string().trim().trim_matches(['\'', '`']).to_ascii_uppercase();
                let module = registry
                    .objects()
                    .iter()
                    .filter(|o| o.object_type == "FUGR")
                    .flat_map(|o| o.files.iter())
                    .flat_map(|f| registry.info(*f).function_modules.iter())
                    .find(|m| m.name.eq_ignore_ascii_case(&fname));
                let Some(module) = module else { continue };
                let mut keyword = String::new();
                for e in &parts {
                    match e {
                        NodeOrToken::Token(t) if t.kind() == K::Keyword => keyword = t.text().to_ascii_uppercase(),
                        NodeOrToken::Node(arg) if arg.kind() == K::NamedArg => {
                            let (direction, actual_is_source) = match keyword.as_str() {
                                "EXPORTING" => (FmDirection::Importing, true),
                                "IMPORTING" => (FmDirection::Exporting, false),
                                "CHANGING" => (FmDirection::Changing, false),
                                _ => continue,
                            };
                            let Some(pname) = arg.first_token().map(|t| t.text().to_ascii_uppercase()) else { continue };
                            let Some(actual) = arg.children().last().filter(|n| n.kind() == K::PathExpr) else { continue };
                            if !plain_target(&actual) {
                                continue;
                            }
                            let Some(formal) = module
                                .typed
                                .iter()
                                .find(|p| p.direction == direction && p.name == pname)
                                .and_then(formal_type)
                            else {
                                continue;
                            };
                            let actual_ty = ft.type_of(&actual);
                            if matches!(actual_ty, Type::ObjectRef(_) | Type::DataRef(_) | Type::GenericObjectRef)
                                || actual_ty.is_unknown()
                            {
                                continue;
                            }
                            let fits = if actual_is_source {
                                assignable_strict(&actual_ty, &formal)
                            } else {
                                assignable_strict(&formal, &actual_ty)
                            };
                            if !fits {
                                let first = actual.first_token().map_or_else(|| node_span(&actual), |t| crate::util::token_span(&t));
                                out.push((first, format!("Function module parameter type not compatible, {pname}")));
                            }
                        }
                        _ => {}
                    }
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(FunctionParameterType);
