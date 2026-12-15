//! `prefix_is_current_class`: `zcl_current=>` and `me->` that can be
//! omitted.

use crate::util::{join_tokens, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

static META: Meta = Meta {
    id: "prefix_is_current_class",
    title: "Prefix is current class",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `zcl_current=>` inside the class itself, `zif_current=>` in types of \
                  the interface itself and `me->` before instance method calls; the fix removes \
                  the prefix. A prefix that a parameter or local declaration makes necessary is \
                  fine.",
    bad_example: "METHOD run.\n  zcl_current=>helper( ).\n  me->do_work( ).\nENDMETHOD.",
    good_example: "METHOD run.\n  helper( ).\n  do_work( ).\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "omit_me_instance_calls",
            description: "Report `me->` before instance method calls (default on).",
        },
        OptionDoc {
            name: "keep_static_calls_in_instance_methods",
            description: "Allow the class prefix on static method calls inside instance methods.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrefixIsCurrentClass {
    pub omit_me_instance_calls: bool,
    pub keep_static_calls_in_instance_methods: bool,
}

impl Default for PrefixIsCurrentClass {
    fn default() -> PrefixIsCurrentClass {
        PrefixIsCurrentClass {
            omit_me_instance_calls: true,
            keep_static_calls_in_instance_methods: false,
        }
    }
}

struct MethodContext {
    names: HashSet<String>,
    instance: bool,
}

/// The name a statement defines: its `Name` node or first identifier,
/// upper case.
fn name_of(stmt: &SyntaxNode) -> Option<String> {
    for e in stmt.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Node(n) if n.kind() == K::Name => {
                return Some(n.text().to_string().trim().to_ascii_uppercase());
            }
            rowan::NodeOrToken::Token(t) if t.kind() == K::Ident => {
                return Some(t.text().to_ascii_uppercase());
            }
            _ => {}
        }
    }
    None
}

fn first_ident(n: &SyntaxNode) -> Option<SyntaxToken> {
    n.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident)
}

fn is_string(t: &SyntaxToken) -> bool {
    matches!(
        t.kind(),
        K::CharLiteral | K::StringLiteral | K::TemplateFull | K::TemplateHead | K::TemplateMiddle | K::TemplateTail
    )
}

/// The start of the next token that opens an argument list right behind
/// `t`, so `t` is the name of a method call.
fn calls_method(t: &SyntaxToken) -> bool {
    let mut next = t.next_token();
    while let Some(n) = next {
        if n.kind() == K::LParen {
            return n.parent().is_some_and(|p| p.kind() == K::ArgList);
        }
        if !n.kind().is_trivia() {
            return false;
        }
        next = n.next_token();
    }
    false
}

impl PrefixIsCurrentClass {
    fn contexts(&self, file: &SourceFile, implementation: &SyntaxNode, class: &str) -> HashMap<usize, std::rc::Rc<MethodContext>> {
        let mut map = HashMap::new();
        let definition = file.syntax().children().find(|b| {
            b.kind() == K::ClassDefinitionBlock
                && b.children()
                    .find_map(Statement::cast)
                    .and_then(|s| name_of(s.syntax()))
                    .is_some_and(|n| n == class)
        });
        for method in implementation.descendants().filter(|n| n.kind() == K::MethodBlock) {
            let mut names = HashSet::new();
            let mut instance = false;
            let method_name = method
                .children()
                .find_map(Statement::cast)
                .and_then(|s| name_of(s.syntax()));
            if let (Some(def), Some(name)) = (&definition, &method_name) {
                let found = def
                    .descendants()
                    .filter_map(Statement::cast)
                    .filter(|s| matches!(s.kind(), K::MethodsStmt | K::ClassMethodsStmt))
                    .find(|s| {
                        name_of(s.syntax()).is_some_and(|n| &n == name)
                    });
                if let Some(s) = found {
                    instance = s.kind() == K::MethodsStmt;
                    for p in s.syntax().children().filter(|c| c.kind() == K::Parameter) {
                        if let Some(t) = p
                            .children_with_tokens()
                            .filter_map(|e| e.into_token())
                            .find(|t| t.kind() == K::Ident)
                        {
                            names.insert(t.text().to_ascii_uppercase());
                        }
                    }
                    // RETURNING VALUE(name)
                    let tokens: Vec<_> = s.syntax().children_with_tokens().filter_map(|e| e.into_token()).collect();
                    if let Some(i) = tokens.iter().position(|t| t.text().eq_ignore_ascii_case("RETURNING"))
                        && let Some(t) = tokens[i..].iter().find(|t| t.kind() == K::Ident)
                    {
                        names.insert(t.text().to_ascii_uppercase());
                    }
                }
            }
            for decl in method.descendants().filter_map(Declaration::cast) {
                if let Some(t) = decl
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident)
                {
                    names.insert(t.text().to_ascii_uppercase());
                }
            }
            for inline in method.descendants().filter(|n| n.kind() == K::InlineDecl) {
                let keyword = inline.first_token().map(|t| t.text().to_ascii_uppercase());
                if matches!(keyword.as_deref(), Some("DATA" | "FINAL"))
                    && let Some(t) = first_ident(&inline)
                {
                    names.insert(t.text().to_ascii_uppercase());
                }
            }
            if names.is_empty() && !(instance && self.keep_static_calls_in_instance_methods) {
                continue;
            }
            let context = std::rc::Rc::new(MethodContext { names, instance });
            for stmt in method.descendants().filter_map(Statement::cast) {
                map.insert(u32::from(stmt.syntax().text_range().start()) as usize, context.clone());
            }
        }
        map
    }

    fn check_classes(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let blocks: Vec<SyntaxNode> = file
            .syntax()
            .children()
            .filter(|b| b.kind() == K::ClassImplementationBlock)
            .chain(file.syntax().children().filter(|b| b.kind() == K::ClassDefinitionBlock))
            .collect();
        for block in blocks {
            let Some(name) = block
                .children()
                .find_map(Statement::cast)
                .and_then(|s| name_of(s.syntax()))
            else {
                continue;
            };
            let access = format!("{name}=>");
            let contexts = if block.kind() == K::ClassImplementationBlock {
                self.contexts(file, &block, &name)
            } else {
                HashMap::new()
            };
            for stmt in block.descendants().filter_map(Statement::cast) {
                let tokens = stmt.tokens();
                let plain: Vec<SyntaxToken> = tokens.iter().filter(|t| !is_string(t)).cloned().collect();
                let concat = join_tokens(&plain).to_ascii_uppercase();
                if concat.contains(&access) {
                    let context = contexts.get(&(u32::from(stmt.syntax().text_range().start()) as usize));
                    let keep = self.keep_static_calls_in_instance_methods && context.is_some_and(|c| c.instance);
                    let found = tokens.iter().enumerate().find_map(|(i, t)| {
                        // `zcl=>(name)` lexes the arrow into the identifier
                        let glued = t.text().eq_ignore_ascii_case(&access);
                        let split = t.text().eq_ignore_ascii_case(&name)
                            && tokens.get(i + 1).is_some_and(|n| n.text() == "=>");
                        if !glued && !split {
                            return None;
                        }
                        let member = tokens.get(if glued { i + 1 } else { i + 2 });
                        if keep && member.is_some_and(|m| calls_method(m) || stmt.kind() == K::CallMethodStmt) {
                            return None;
                        }
                        let shadowed = member.is_some_and(|m| {
                            context.is_some_and(|c| c.names.contains(&m.text().to_ascii_uppercase()))
                        });
                        (!shadowed).then(|| t.clone())
                    });
                    if let Some(t) = found {
                        let start = token_span(&t).start;
                        let span = Span::new(start, start + name.len() as u32 + 2);
                        cx.report_with_fix(
                            span,
                            format!("Reference to current class can be omitted: \"{access}\""),
                            Fix::safe("Remove the class prefix", vec![TextEdit::delete(span)]),
                        );
                    }
                } else if self.omit_me_instance_calls && concat.contains("ME->") {
                    // me->method( ), also me->zif_intf~method( )
                    let found = tokens.iter().enumerate().find(|(i, t)| {
                        if !t.text().eq_ignore_ascii_case("ME") || tokens.get(i + 1).is_none_or(|n| n.text() != "->") {
                            return false;
                        }
                        let mut j = i + 2;
                        while tokens.get(j + 1).is_some_and(|n| n.text() == "~") {
                            j += 2;
                        }
                        tokens.get(j).is_some_and(|m| m.kind() == K::Ident && calls_method(m))
                    });
                    if let Some((_, me)) = found {
                        let start = token_span(me).start;
                        let span = Span::new(start, start + 4);
                        cx.report_with_fix(
                            span,
                            "Omit 'me->' in instance calls",
                            Fix::safe("Remove me->", vec![TextEdit::delete(span)]),
                        );
                    }
                }
            }
        }
    }

    fn check_interfaces(&self, file: &SourceFile, cx: &mut Context<'_>) {
        for block in file.syntax().children().filter(|b| b.kind() == K::InterfaceBlock) {
            let Some(name) = block
                .children()
                .find_map(Statement::cast)
                .and_then(|s| name_of(s.syntax()))
            else {
                continue;
            };
            let access = format!("{name}=>");
            for type_name in block.descendants().filter(|n| n.kind() == K::TypeName) {
                let tokens = crate::util::node_tokens(&type_name);
                if !join_tokens(&tokens).to_ascii_uppercase().starts_with(&access) {
                    continue;
                }
                let Some(arrow) = tokens.iter().find(|t| t.text() == "=>") else { continue };
                let arrow = token_span(arrow);
                let span = Span::new(arrow.start.saturating_sub(name.len() as u32), arrow.end);
                cx.report_with_fix(
                    token_span(&tokens[0]),
                    "Reference to current interface can be omitted",
                    Fix::safe("Remove the interface prefix", vec![TextEdit::delete(span)]),
                );
            }
        }
    }
}

impl Rule for PrefixIsCurrentClass {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        self.check_classes(file, cx);
        self.check_interfaces(file, cx);
    }
}

declare_rule!(PrefixIsCurrentClass);
