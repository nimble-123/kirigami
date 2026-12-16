//! `omit_parameter_name`: the name of the default parameter in a call with
//! a single parameter (`meth( iv_name = x )`).

use crate::util::{token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxNode, SyntaxToken};
use kirigami_semantic::builtin;
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::info::{MethodDef, ParamDirection};
use kirigami_semantic::symbols::Context as Scope;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "omit_parameter_name",
    title: "Omit parameter name",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports the parameter name in calls with a single parameter when it is the \
                  default importing parameter of the method (the only importing parameter, \
                  the `PREFERRED PARAMETER` or the only one that is not optional). Calls of \
                  methods kirigami cannot resolve are not checked; interfaces are not checked. \
                  <https://github.com/SAP/styleguides/blob/main/clean-abap/CleanABAP.md#omit-the-parameter-name-in-single-parameter-calls>",
    bad_example: "method( param = 2 ).",
    good_example: "method( 2 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OmitParameterName {}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect()
}

/// The default importing parameter, as abaplint's getDefaultImporting.
fn default_importing(m: &MethodDef) -> Option<String> {
    let importing: Vec<_> = m
        .parameters
        .iter()
        .filter(|p| p.direction == ParamDirection::Importing)
        .collect();
    if importing.is_empty() {
        return None;
    }
    if importing.len() == 1 {
        return Some(importing[0].name.name.to_ascii_uppercase());
    }
    if let Some(p) = &m.preferred {
        return Some(p.clone());
    }
    let required: Vec<_> = importing.iter().filter(|p| !p.optional).collect();
    if required.len() == 1 {
        return Some(required[0].name.name.to_ascii_uppercase());
    }
    None
}

/// The parameter name and the first token of the value of a `NamedArg`.
fn name_and_value(arg: &SyntaxNode) -> Option<(SyntaxToken, SyntaxElement)> {
    let parts = significant(arg);
    let name = match parts.first()? {
        NodeOrToken::Token(t) if t.kind() == K::Ident => t.clone(),
        NodeOrToken::Node(n) if n.kind() == K::PathExpr => {
            let inner = significant(n);
            match inner.as_slice() {
                [NodeOrToken::Token(t)] if t.kind() == K::Ident => t.clone(),
                _ => return None,
            }
        }
        _ => return None,
    };
    let eq = parts
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Operator && t.text() == "="))?;
    let value = parts.get(eq + 1)?.clone();
    Some((name, value))
}

struct Candidate {
    /// The class and the method, resolved later.
    target: Target,
    arg: SyntaxNode,
}

enum Target {
    /// A method of the class a path prefix has.
    Path {
        path: SyntaxNode,
        prefix: usize,
        method: String,
    },
    Own {
        at: SyntaxNode,
        method: String,
    },
    Static {
        class: String,
        method: String,
    },
    Constructor(String),
    /// The constructor of the class of the target of an assignment.
    AssignedConstructor(SyntaxNode),
}

/// `target = NEW #( … )`
fn inferred_target(new: &SyntaxNode) -> Option<Target> {
    let stmt = new.parent().filter(|p| p.kind() == K::AssignmentStmt)?;
    let target = stmt.children().next().filter(|t| t.kind() == K::PathExpr)?;
    Some(Target::AssignedConstructor(target))
}

impl Rule for OmitParameterName {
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
        let mut candidates = Vec::new();
        for node in file.syntax().descendants() {
            match node.kind() {
                K::PathExpr => {
                    // abaplint does not look into the arguments of calls,
                    // nor at `CALL METHOD`
                    if node.parent().is_some_and(|p| p.kind() == K::CallMethodStmt)
                        || node
                            .ancestors()
                            .skip(1)
                            .take_while(|a| !a.kind().is_statement())
                            .any(|a| a.kind() == K::ArgList)
                    {
                        continue;
                    }
                    let parts = significant(&node);
                    for (i, e) in parts.iter().enumerate() {
                        let NodeOrToken::Node(args) = e else { continue };
                        if args.kind() != K::ArgList || i == 0 {
                            continue;
                        }
                        if args.children().any(|c| c.kind() == K::ParamGroup) {
                            continue;
                        }
                        // as abaplint counts: not into the found ones
                        let named: Vec<_> = args
                            .descendants()
                            .filter(|d| d.kind() == K::NamedArg)
                            .filter(|d| {
                                !d.ancestors()
                                    .skip(1)
                                    .take_while(|a| a != args)
                                    .any(|a| a.kind() == K::NamedArg)
                            })
                            .collect();
                        if named.len() != 1 {
                            continue;
                        }
                        let arg = named[0].clone();
                        if arg.parent().as_ref() != Some(args) {
                            continue;
                        }
                        let Some(NodeOrToken::Token(name)) = parts.get(i - 1) else { continue };
                        if name.kind() != K::Ident {
                            continue;
                        }
                        let mut method = name.text().to_ascii_uppercase();
                        let mut j = i - 1;
                        // `intf~meth( )`
                        if j >= 2
                            && let (Some(NodeOrToken::Token(tilde)), Some(NodeOrToken::Token(intf))) =
                                (parts.get(j - 1), parts.get(j - 2))
                            && tilde.text() == "~"
                            && intf.kind() == K::Ident
                        {
                            method = format!("{}~{method}", intf.text().to_ascii_uppercase());
                            j -= 2;
                        }
                        let target = if j == 0 {
                            Target::Own {
                                at: node.clone(),
                                method,
                            }
                        } else {
                            match parts.get(j - 1) {
                                Some(NodeOrToken::Token(sel)) if sel.text() == "->" => Target::Path {
                                    path: node.clone(),
                                    prefix: j - 1,
                                    method,
                                },
                                Some(NodeOrToken::Token(sel)) if sel.text() == "=>" && j == 2 => {
                                    let Some(NodeOrToken::Token(class)) = parts.first() else {
                                        continue;
                                    };
                                    Target::Static {
                                        class: class.text().to_ascii_uppercase(),
                                        method,
                                    }
                                }
                                _ => continue,
                            }
                        };
                        candidates.push(Candidate { target, arg });
                    }
                }
                K::ConstructorExpr => {
                    let parts = significant(&node);
                    let is_new = parts
                        .first()
                        .and_then(|e| e.as_token())
                        .is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"));
                    if !is_new {
                        continue;
                    }
                    let Some(class) = node.children().find(|c| c.kind() == K::TypeName) else {
                        continue;
                    };
                    let class: String = class
                        .descendants_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .filter(|t| !t.kind().is_trivia())
                        .map(|t| t.text().to_ascii_uppercase())
                        .collect();
                    let class = if class == "#" {
                        // `ref = NEW #( … )`: the type of the target
                        match inferred_target(&node) {
                            Some(t) => t,
                            None => continue,
                        }
                    } else {
                        Target::Constructor(class)
                    };
                    if node
                        .ancestors()
                        .skip(1)
                        .take_while(|a| !a.kind().is_statement())
                        .any(|a| a.kind() == K::ConstructorExpr)
                    {
                        continue;
                    }
                    let named: Vec<_> = node.children().filter(|c| c.kind() == K::NamedArg).collect();
                    if named.len() != 1 || node.children().any(|c| c.kind() == K::ParamGroup) {
                        continue;
                    }
                    candidates.push(Candidate {
                        target: class,
                        arg: named[0].clone(),
                    });
                }
                _ => {}
            }
        }
        if candidates.is_empty() {
            return;
        }
        let found = with_file_typer(cx, file, |ft| {
            let mut out = Vec::new();
            for c in candidates {
                let default = match resolve(ft, &c.target) {
                    Some(def) => default_importing(&def),
                    None => match &c.target {
                        Target::Own { method, .. }
                            if !matches!(method.as_str(), "XSDBOOL" | "BOOLC" | "BOOLX") =>
                        {
                            builtin::default_parameter(method).map(str::to_string)
                        }
                        _ => None,
                    },
                };
                let Some(default) = default else { continue };
                let Some((name, value)) = name_and_value(&c.arg) else { continue };
                if !name.text().trim_start_matches('!').eq_ignore_ascii_case(&default) {
                    continue;
                }
                let start = token_span(&name).start;
                let end = match &value {
                    NodeOrToken::Token(t) => token_span(t).start,
                    NodeOrToken::Node(n) => n
                        .descendants_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .find(|t| !t.kind().is_trivia())
                        .map_or(start, |t| token_span(&t).start),
                };
                out.push((Span::new(start, end), default));
            }
            out
        });
        for (span, name) in found {
            cx.report_with_fix(
                span,
                format!("Omit default parameter name \"{name}\""),
                Fix {
                    title: "Omit the parameter name".into(),
                    edits: vec![TextEdit::replace(span, String::new())],
                    safe: true,
                },
            );
        }
    }
}

fn resolve(ft: &FileTyper<'_, '_>, target: &Target) -> Option<MethodDef> {
    let typer = ft.typer;
    match target {
        Target::Path { path, prefix, method } => match ft.path_prefix_type(path, *prefix) {
            Type::ObjectRef(c) => typer.method_def(&c, method).map(|(_, m)| m),
            _ => None,
        },
        Target::Own { at, method } => match place_of(at).context {
            Scope::Class(c) => typer.method_def(&c, method).map(|(_, m)| m),
            _ => None,
        },
        Target::Static { class, method } => typer.method_def(class, method).map(|(_, m)| m),
        Target::Constructor(class) => typer.method_def(class, "CONSTRUCTOR").map(|(_, m)| m),
        Target::AssignedConstructor(target) => match ft.type_of(target) {
            Type::ObjectRef(c) => typer.method_def(&c, "CONSTRUCTOR").map(|(_, m)| m),
            _ => None,
        },
    }
}

declare_rule!(OmitParameterName);
