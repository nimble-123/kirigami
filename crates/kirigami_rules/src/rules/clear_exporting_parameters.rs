//! `clear_exporting_parameters`: `EXPORTING` parameters passed by
//! reference that are read before they are cleared or assigned.

use crate::flow::{Kind, Procedure, object_supported};
use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::place_of;
use kirigami_semantic::info::{FmDirection, ParamDirection};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "clear_exporting_parameters",
    title: "Clear EXPORTING parameters",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide],
    severity: Severity::Error,
    description: "Reports the first read of an `EXPORTING` parameter passed by reference before \
                  it is cleared or assigned: it can still contain a value supplied by the caller. \
                  Reading and writing it in the same statement is reported. `IS SUPPLIED` and \
                  `IS REQUESTED` do not read the value; `GET REFERENCE OF` and `ASSIGN … TO` count \
                  as writes. Objects with syntax errors are not checked.",
    bad_example: "METHOD foo.\n  ev_result = ev_result + 1.\nENDMETHOD.",
    good_example: "METHOD foo.\n  CLEAR ev_result.\n  ev_result = ev_result + 1.\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "skip_names",
        description: "Parameter names that are not checked, case insensitive.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearExportingParameters {
    pub skip_names: Vec<String>,
}

fn method_name(block: &SyntaxNode) -> Option<(String, String)> {
    let name = block
        .children()
        .find(|n| n.kind() == K::MethodStmt)?
        .children()
        .find(|n| n.kind() == K::Name)?
        .text()
        .to_string()
        .trim()
        .to_ascii_uppercase();
    let class = block
        .ancestors()
        .find(|n| n.kind() == K::ClassImplementationBlock)?
        .children()
        .find(|n| n.kind() == K::ClassImplementationStmt)?
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| t.kind() == K::Ident)?
        .text()
        .to_ascii_uppercase();
    Some((class, name))
}

/// The token is the operand of `IS [NOT] SUPPLIED` or `IS [NOT] REQUESTED`.
fn supplied_check(token: &SyntaxToken) -> bool {
    token.parent_ancestors().take_while(|a| !a.kind().is_statement()).any(|a| {
        if a.kind() != K::ComparisonExpr {
            return false;
        }
        let words: Vec<String> = a
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind() == K::Keyword)
            .map(|t| t.text().to_ascii_uppercase())
            .collect();
        words.iter().any(|w| w == "SUPPLIED" || w == "REQUESTED")
    })
}

/// The first read of a parameter, unless a statement before writes it.
fn first_unwritten_read(p: &Procedure<'_>, name: &str) -> Option<(Span, String)> {
    let mut first_read: Option<(usize, SyntaxToken)> = None;
    let mut first_write: Option<usize> = None;
    for o in p.name_occurrences(name) {
        let node = &p.statements[o.statement].node;
        // a declaration only refers to the type, a named argument's name is the formal parameter
        let formal = o.token.parent().is_some_and(|a| a.kind() == K::NamedArg)
            && o.token.parent().and_then(|a| a.first_token()).as_ref() == Some(&o.token);
        if formal
            || matches!(
                node.kind(),
                K::DataStmt | K::FieldSymbolStmt | K::TypesStmt | K::ConstantsStmt | K::StaticsStmt
            )
        {
            continue;
        }
        let write = match o.kind {
            Kind::Write => true,
            Kind::Escape => matches!(node.kind(), K::AssignStmt | K::GetReferenceStmt),
            Kind::Read => false,
        };
        if write {
            first_write = Some(first_write.map_or(o.statement, |w| w.min(o.statement)));
        } else if !supplied_check(&o.token) && first_read.is_none() {
            first_read = Some((o.statement, o.token.clone()));
        }
    }
    let (read_statement, token) = first_read?;
    if first_write.is_some_and(|w| w < read_statement) {
        return None;
    }
    Some((
        token_span(&token),
        format!(
            "EXPORTING parameter \"{}\" read before it is cleared or assigned",
            name.to_ascii_lowercase()
        ),
    ))
}

impl Rule for ClearExportingParameters {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") || !object_supported(cx) {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        let skip: Vec<String> = self.skip_names.iter().map(|s| s.to_ascii_uppercase()).collect();
        let cx_file = cx.file.id;
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for block in file.syntax().descendants().filter(|n| n.kind() == K::MethodBlock) {
                let Some((class, method)) = method_name(&block) else { continue };
                let Some(params) = ft.typer.method_parameters(&class, &method) else { continue };
                let p = Procedure::new(file, block.clone(), info);
                for (fid, d) in params {
                    let pinfo = ft.typer.registry.info(fid);
                    let exporting_by_reference = pinfo
                        .classes
                        .iter()
                        .flat_map(|c| c.methods.iter())
                        .chain(pinfo.interfaces.iter().flat_map(|i| i.methods.iter()))
                        .flat_map(|m| m.parameters.iter())
                        .any(|mp| mp.name.span == d.span && mp.direction == ParamDirection::Exporting && !mp.by_value);
                    let name = d.name.trim_start_matches('!').to_string();
                    if !exporting_by_reference || skip.contains(&name) {
                        continue;
                    }
                    let ty = ft.typer.decl_type(d);
                    if ty.is_void() || ty.is_unknown() {
                        continue;
                    }
                    // a local declaration of the same name hides the parameter
                    if info.symbols.decls.iter().any(|l| {
                        l.name == name && l.kind != kirigami_semantic::symbols::DeclKind::Parameter && {
                            let r = block.text_range();
                            u32::from(r.start()) <= l.span.start && l.span.start < u32::from(r.end())
                        }
                    }) {
                        continue;
                    }
                    out.extend(first_unwritten_read(&p, &name));
                }
            }
            if let Some(object) = ft.typer.registry.object_of(cx_file) {
                let modules: Vec<_> = ft
                    .typer
                    .registry
                    .files_of(object)
                    .flat_map(|(_, i)| i.function_modules.iter())
                    .collect();
                for block in file.syntax().descendants().filter(|n| n.kind() == K::FunctionBlock) {
                    let Some(stmt) = block.children().find(|n| n.kind() == K::FunctionStmt) else { continue };
                    let Some(fname) = stmt
                        .descendants_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .filter(|t| !t.kind().is_trivia() && t.kind() != K::Keyword && t.kind() != K::Period)
                        .map(|t| t.text().to_ascii_uppercase())
                        .next()
                    else {
                        continue;
                    };
                    let Some(module) = modules.iter().find(|m| m.name.eq_ignore_ascii_case(&fname)) else { continue };
                    let p = Procedure::new(file, block.clone(), info);
                    let place = place_of(&block);
                    for param in module.typed.iter().filter(|p| p.direction == FmDirection::Exporting) {
                        let name = &param.name;
                        if !param.reference || skip.contains(name) {
                            continue;
                        }
                        if let Some(ty) = &param.ty {
                            let ty = ty.split('-').next().unwrap_or(ty);
                            let t = ft.typer.type_name(ty, &place);
                            if t.is_void() || t.is_unknown() {
                                continue;
                            }
                        }
                        out.extend(first_unwritten_read(&p, name));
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

declare_rule!(ClearExportingParameters);
