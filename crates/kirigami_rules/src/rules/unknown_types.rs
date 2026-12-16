//! `unknown_types`: declarations whose type cannot be resolved.

use crate::util::{node_span, with_file_typer};
use kirigami_parser::abap::SyntaxKind as K;
use rowan::NodeOrToken;
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use kirigami_semantic::info::ParamDirection;
use kirigami_semantic::symbols::{Decl, DeclKind, Owner};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

static META: Meta = Meta {
    id: "unknown_types",
    title: "Unknown types",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports data, types and method parameters whose type cannot be resolved: a \
                  type, class or interface in the error namespace (`error_namespace`) that the \
                  project does not have. Types outside the error namespace are taken as SAP \
                  standard and not reported. Per class or interface only the first method \
                  parameter with an unknown type is reported (`RETURNING` first, then \
                  `IMPORTING`, `EXPORTING`, `CHANGING`).",
    bad_example: "DATA lv_value TYPE zmissing_type.",
    good_example: "DATA lv_value TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnknownTypes {}

/// abaplint's containsUnknown: through structures and tables, not
/// references.
fn contains_unknown(t: &Type) -> Option<String> {
    match t {
        Type::Unknown(r) => Some(r.to_string()),
        Type::Structure(c) => c.iter().find_map(|c| contains_unknown(&c.ty)),
        Type::Table(t) => contains_unknown(&t.row),
        _ => None,
    }
}

fn direction_rank(d: ParamDirection) -> u8 {
    match d {
        ParamDirection::Returning => 0,
        ParamDirection::Importing => 1,
        ParamDirection::Exporting => 2,
        ParamDirection::Changing => 3,
    }
}

impl Rule for UnknownTypes {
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
        let registry = cx.registry;
        // abaplint checks an include only as part of the programs that
        // include it
        if let Some(object) = registry.object_of(cx.file.id)
            && registry.object(object).object_type == "PROG"
            && registry.files_of(object).any(|(_, i)| i.metadata && i.program_include)
            && registry.include_graph().includers(cx.file.id).is_empty()
        {
            return;
        }
        let info = registry.info(cx.file.id);
        let decls = &info.symbols.decls;
        if decls.is_empty() {
            return;
        }
        // the direction of each method parameter, by class and method
        let direction = |class: &str, method: &str, name: &str| -> Option<(ParamDirection, usize)> {
            let methods = info
                .classes
                .iter()
                .find(|c| c.name.is(class))
                .map(|c| &c.methods)
                .or_else(|| info.interfaces.iter().find(|i| i.name.is(class)).map(|i| &i.methods))?;
            let (index, m) = methods.iter().enumerate().find(|(_, m)| m.name.is(method))?;
            let p = m.parameters.iter().find(|p| p.name.is(name))?;
            Some((p.direction, index))
        };
        // Parameters of an interface method that a class of the same object
        // implements are variables of that implementation, as in abaplint.
        let own_object = registry.object_of(cx.file.id);
        let implemented_here = |interface: &str, method: &str| -> bool {
            let wanted = format!("{interface}~{method}");
            registry.files_mentioning(interface).any(|f| {
                let fi = registry.info(f);
                !fi.syntax_errors
                    && registry.object_of(f) == own_object
                    && fi.implementations.iter().any(|c| c.methods.iter().any(|m| m.is(&wanted)))
            })
        };
        let reports = with_file_typer(cx, file, |ft| {
            // by position: the first message wins
            let mut out: BTreeMap<Span, String> = BTreeMap::new();
            // the first parameter per class or interface
            let mut first: BTreeMap<String, (usize, u8, Span, String)> = BTreeMap::new();
            let mut variables: Vec<(Span, String)> = Vec::new();
            for d in decls.iter() {
                let Some(reason) = self.unknown_of(ft, d) else { continue };
                match &d.owner {
                    Owner::Member {
                        class,
                        method: Some(method),
                        interface,
                    } => {
                        let Some((dir, index)) = direction(class, method, &d.name) else {
                            continue;
                        };
                        let key = (index, direction_rank(dir));
                        let entry = first.entry(class.clone()).or_insert((
                            key.0,
                            key.1,
                            d.span,
                            reason.clone(),
                        ));
                        if (key.0, key.1) < (entry.0, entry.1) {
                            *entry = (key.0, key.1, d.span, reason.clone());
                        }
                        let message = format!("Variable \"{}\" contains unknown: {reason}", d.name);
                        if !interface {
                            variables.push((d.span, message));
                        } else {
                            if implemented_here(class, method) {
                                variables.push((d.span, message));
                            }
                        }
                    }
                    _ => {
                        let what = if d.kind == DeclKind::Type { "Type" } else { "Variable" };
                        variables.push((d.span, format!("{what} \"{}\" contains unknown: {reason}", d.name)));
                    }
                }
            }
            for (_, _, span, reason) in first.into_values() {
                out.entry(span).or_insert(format!("Contains unknown, {reason}"));
            }
            for (span, m) in variables {
                out.entry(span).or_insert(m);
            }
            // classes and interfaces named in RAISING and INTERFACES
            for stmt in ft.root.descendants().filter(|n| {
                matches!(n.kind(), K::MethodsStmt | K::ClassMethodsStmt | K::InterfacesStmt)
            }) {
                let mut raising = stmt.kind() == K::InterfacesStmt;
                for e in stmt.children_with_tokens() {
                    match e {
                        NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                            let k = t.text();
                            if k.eq_ignore_ascii_case("RAISING") {
                                raising = true;
                            } else if !k.eq_ignore_ascii_case("RESUMABLE") {
                                raising = stmt.kind() == K::InterfacesStmt && raising;
                            }
                        }
                        NodeOrToken::Node(n) if raising && n.kind() == K::TypeName => {
                            let name = n.text().to_string().trim().to_ascii_uppercase();
                            if !name.is_empty()
                                && ft.typer.class(&name).is_none()
                                && ft.typer.ddic.in_error_namespace(&name)
                            {
                                out.entry(node_span(&n)).or_insert(format!("{name} unknown"));
                            }
                        }
                        _ => {}
                    }
                }
            }
            out
        });
        for (span, message) in reports {
            cx.report(span, message);
        }
    }
}

impl UnknownTypes {
    fn unknown_of(&self, ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>, d: &Decl) -> Option<String> {
        contains_unknown(&ft.decl_type(d))
    }
}

declare_rule!(UnknownTypes);
