//! `method_implemented_twice`: a method defined or implemented twice.

use crate::util::has_syntax_errors;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "method_implemented_twice",
    title: "Method implemented twice",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports a method that a class implementation implements twice, or that a \
                  class or interface definition defines twice.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MethodImplementedTwice {}

impl Rule for MethodImplementedTwice {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &SourceFile, cx: &mut Context<'_>) {
        if has_syntax_errors(cx) {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        let mut out: Vec<(Span, String)> = Vec::new();
        let mut twice = |names: &mut dyn Iterator<Item = (&str, Span)>, what: &str| {
            let mut seen = HashSet::new();
            for (name, span) in names {
                let name = name.to_ascii_uppercase();
                if !seen.insert(name.clone()) {
                    out.push((span, format!("Method {name} {what} twice")));
                }
            }
        };
        for imp in &info.implementations {
            twice(&mut imp.methods.iter().map(|m| (m.name.as_str(), m.span)), "implemented");
        }
        for def in &info.classes {
            twice(&mut def.methods.iter().map(|m| (m.name.name.as_str(), m.name.span)), "defined");
        }
        // abaplint words duplicate interface methods as implemented twice
        for def in &info.interfaces {
            twice(&mut def.methods.iter().map(|m| (m.name.name.as_str(), m.name.span)), "implemented");
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(MethodImplementedTwice);
