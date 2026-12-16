//! `forbidden_types`: configured global types, known or void.

use crate::util::{node_span, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::symbols::DeclKind;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

static META: Meta = Meta {
    id: "forbidden_types",
    title: "Forbidden Types",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports references to dictionary types, database tables, classes and interfaces \
                  whose name matches one of the regular expressions in `check` (case-insensitive), \
                  whether the type is known or void. Types declared locally or in a class or \
                  interface, and local classes and interfaces, are not checked. Example: `check = \
                  [\"^boolean$\", \"^char1$\", \"^cl_gui_\"]`.",
    bad_example: "DATA foo TYPE boolean.",
    good_example: "DATA foo TYPE abap_bool.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check",
        description: "The forbidden global types as regular expressions.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenTypes {
    pub check: Vec<String>,
}

impl Rule for ForbiddenTypes {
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
        let checks: Vec<_> = self
            .check
            .iter()
            .filter_map(|c| RegexBuilder::new(c).case_insensitive(true).build().ok())
            .collect();
        if checks.is_empty() {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        let forbidden = |name: &str| checks.iter().any(|c| c.is_match(name));
        let local_class = |name: &str| {
            info.classes.iter().any(|c| !c.is_global && c.name.is(name))
                || info.interfaces.iter().any(|i| !i.is_global && i.name.is(name))
        };
        let local_type = |name: &str| {
            info.symbols
                .decls
                .iter()
                .any(|d| d.kind == DeclKind::Type && d.name.eq_ignore_ascii_case(name))
        };
        let mut found: BTreeMap<Span, String> = BTreeMap::new();
        for node in file.syntax().descendants() {
            match node.kind() {
                K::TypeName => {
                    let text = node.text().to_string();
                    let text = text.trim();
                    if text.is_empty() || text == "#" {
                        continue;
                    }
                    let name = match text.split_once("=>") {
                        Some((class, _)) => class,
                        None => text.split('-').next().unwrap_or(text),
                    };
                    let upper = name.to_ascii_uppercase();
                    if local_class(name)
                        || (!text.contains("=>")
                            && (kirigami_semantic::types::builtin(&upper, None, None).is_some()
                                || matches!(upper.as_str(), "ANY" | "DATA" | "OBJECT" | "TABLE" | "STANDARD" | "CLIKE" | "CSEQUENCE" | "XSEQUENCE" | "NUMERIC" | "SIMPLE" | "DECFLOAT" | "INDEX" | "HASHED" | "SORTED")
                                || local_type(name)))
                    {
                        continue;
                    }
                    if forbidden(name) {
                        found.entry(node_span(&node)).or_insert(format!("Forbidden type: {upper}"));
                    }
                }
                K::PathExpr => {
                    let mut tokens = node
                        .children_with_tokens()
                        .filter(|e| !e.kind().is_trivia())
                        .filter_map(|e| e.into_token());
                    let (Some(first), Some(sep)) = (tokens.next(), tokens.next()) else { continue };
                    if sep.text() == "=>" && !local_class(first.text()) && forbidden(first.text()) {
                        found
                            .entry(token_span(&first))
                            .or_insert(format!("Forbidden type: {}", first.text().to_ascii_uppercase()));
                    }
                }
                _ => {}
            }
        }
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(ForbiddenTypes);
