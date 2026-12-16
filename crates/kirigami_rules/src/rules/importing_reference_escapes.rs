//! `importing_reference_escapes`: a data reference to an `IMPORTING`
//! parameter passed by reference that leaves the method.

use crate::flow::object_supported;
use crate::util::{statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::info::ParamDirection;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "importing_reference_escapes",
    title: "Reference to an IMPORTING parameter leaves the method",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `GET REFERENCE OF x INTO r` and `r = REF #( x )` where `x` is an \
                  `IMPORTING` parameter passed by reference, a component or row of it, or a field \
                  symbol the method assigned from one, and `r` is a `RETURNING`, `EXPORTING` or \
                  `CHANGING` parameter: the reference stays write-protected for whoever receives \
                  it. Objects with syntax errors are not checked.",
    bad_example: "METHOD component_of.\n  ASSIGN COMPONENT name OF STRUCTURE node TO FIELD-SYMBOL(<component>).\n  result = REF #( <component> ).\nENDMETHOD.",
    good_example: "METHOD component_of.\n  ASSIGN COMPONENT name OF STRUCTURE node TO FIELD-SYMBOL(<component>).\n  result = NEW string( <component> ).\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImportingReferenceEscapes {}

fn tokens(node: &SyntaxNode) -> Vec<String> {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

fn via_reference(t: &[String]) -> bool {
    t.iter().any(|x| x == "->" || x == "=>" || x == "->*")
}

/// The name a plain operand starts with, unless it goes through a reference.
fn root_name(node: Option<&SyntaxNode>) -> Option<String> {
    let node = node?;
    if node.kind() != K::PathExpr {
        return None;
    }
    let t = tokens(node);
    if via_reference(&t) {
        return None;
    }
    let first = node
        .children_with_tokens()
        .find(|e| !e.kind().is_trivia())?
        .into_token()
        .filter(|t| t.kind() == K::Ident)?;
    Some(first.text().to_ascii_uppercase())
}

/// The operand right after a keyword.
fn after_keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxNode> {
    let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    let i = parts
        .iter()
        .position(|e| e.as_token().is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word)))?;
    parts.get(i + 1)?.as_node().cloned()
}

fn field_symbol_target(node: &SyntaxNode) -> Option<String> {
    let target = match node.kind() {
        K::AssignStmt => after_keyword(node, "TO"),
        _ => after_keyword(node, "ASSIGNING"),
    }?;
    let names: Vec<String> = target
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Ident)
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    match names.as_slice() {
        [n] if n.starts_with('<') => Some(n.clone()),
        _ => None,
    }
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

impl Rule for ImportingReferenceEscapes {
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
        let found = with_file_typer(cx, file, |ft| {
            let mut out: Vec<(Span, String)> = Vec::new();
            for block in file.syntax().descendants().filter(|n| n.kind() == K::MethodBlock) {
                let Some((class, method)) = method_name(&block) else { continue };
                let Some(params) = ft.typer.method_parameters(&class, &method) else { continue };
                let mut protected: HashSet<String> = HashSet::new();
                let mut outbound: HashSet<String> = HashSet::new();
                for (fid, d) in params {
                    let info = ft.typer.registry.info(fid);
                    let Some(mp) = info
                        .classes
                        .iter()
                        .flat_map(|c| c.methods.iter())
                        .chain(info.interfaces.iter().flat_map(|i| i.methods.iter()))
                        .flat_map(|m| m.parameters.iter())
                        .find(|mp| mp.name.span == d.span)
                    else {
                        continue;
                    };
                    let name = d.name.trim_start_matches('!').to_string();
                    match mp.direction {
                        ParamDirection::Importing if !mp.by_value => {
                            protected.insert(name);
                        }
                        ParamDirection::Importing => {}
                        _ => {
                            outbound.insert(name);
                        }
                    }
                }
                if protected.is_empty() {
                    continue;
                }
                for node in block.descendants().filter(|n| n.kind().is_statement()) {
                    let track = |protected: &mut HashSet<String>, source: Option<SyntaxNode>| {
                        let Some(fs) = field_symbol_target(&node) else { return };
                        if root_name(source.as_ref()).is_some_and(|r| protected.contains(&r)) {
                            protected.insert(fs);
                        } else {
                            protected.remove(&fs);
                        }
                    };
                    let (source, target) = match node.kind() {
                        K::AssignStmt => {
                            let before_to: Vec<String> = node
                                .children_with_tokens()
                                .filter(|e| !e.kind().is_trivia())
                                .take_while(|e| !e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("TO")))
                                .flat_map(|e| match e {
                                    NodeOrToken::Node(n) => tokens(&n),
                                    NodeOrToken::Token(t) => vec![t.text().to_ascii_uppercase()],
                                })
                                .collect();
                            let source = if via_reference(&before_to) {
                                None
                            } else {
                                node.children().find(|c| c.kind() == K::PathExpr)
                            };
                            track(&mut protected, source);
                            continue;
                        }
                        K::LoopStmt => {
                            track(&mut protected, after_keyword(&node, "AT"));
                            continue;
                        }
                        K::ReadTableStmt => {
                            track(&mut protected, node.children().next());
                            continue;
                        }
                        K::GetReferenceStmt => (after_keyword(&node, "OF"), after_keyword(&node, "INTO")),
                        K::AssignmentStmt => {
                            let children: Vec<_> = node.children().collect();
                            let [target, source] = children.as_slice() else { continue };
                            let is_ref = source.kind() == K::ConstructorExpr
                                && source.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("REF"))
                                && source.children().any(|c| c.kind() == K::TypeName);
                            if !is_ref {
                                continue;
                            }
                            let operand = source.children().filter(|c| c.kind() != K::TypeName).last();
                            (operand, Some(target.clone()))
                        }
                        _ => continue,
                    };
                    let Some(root) = root_name(source.as_ref()) else { continue };
                    let Some(target) = target else { continue };
                    if !protected.contains(&root) {
                        continue;
                    }
                    let t = tokens(&target);
                    if via_reference(&t) {
                        continue;
                    }
                    let Some(first) = t.first() else { continue };
                    if !outbound.contains(first) {
                        continue;
                    }
                    let Some(stmt) = Statement::cast(node.clone()) else { continue };
                    out.push((
                        statement_span(&stmt),
                        format!(
                            "Reference to IMPORTING parameter data leaves the method through parameter {}, \
                             it is write-protected for whoever receives it",
                            first.to_ascii_lowercase()
                        ),
                    ));
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(ImportingReferenceEscapes);
