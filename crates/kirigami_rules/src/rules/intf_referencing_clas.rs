//! `intf_referencing_clas`: a global interface that refers to a class.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::symbols::find_class;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "intf_referencing_clas",
    title: "INTF referencing CLAS",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports global interfaces that refer to a class of the project or its \
                  dependencies (`TYPE REF TO zcl_x`, `zcl_x=>ty`). Only the interface itself is \
                  checked, not what it uses; exception classes and classes outside the project \
                  are not reported.",
    bad_example: "INTERFACE zif_bar PUBLIC.\n  METHODS get RETURNING VALUE(ro) TYPE REF TO zcl_foo.\nENDINTERFACE.",
    good_example: "INTERFACE zif_bar PUBLIC.\n  METHODS get RETURNING VALUE(ro) TYPE REF TO zif_foo.\nENDINTERFACE.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow",
        description: "Regular expressions (case insensitive) of classes that may be referenced.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IntfReferencingClas {
    pub allow: Vec<String>,
}

fn is_exception(cx: &Context<'_>, name: &str) -> bool {
    if name.eq_ignore_ascii_case("CX_ROOT") {
        return true;
    }
    let Some(def) = find_class(cx.registry, &[], name) else {
        return false;
    };
    let Some(mut superclass) = def.superclass.clone() else {
        return false;
    };
    for _ in 0..10 {
        match find_class(cx.registry, &[], &superclass).and_then(|d| d.superclass.clone()) {
            Some(s) => superclass = s,
            None => break,
        }
    }
    let s = superclass.to_ascii_lowercase();
    let re = Regex::new(r"^(.?cx_.*|/.+/cx_.*)$").expect("valid");
    re.is_match(&s)
}

impl Rule for IntfReferencingClas {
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
        let Some(name) = cx.file.name else { return };
        if name.object_type != "INTF" || !name.is_main() {
            return;
        }
        let allow: Vec<Regex> = self
            .allow
            .iter()
            .filter_map(|a| RegexBuilder::new(a).case_insensitive(true).build().ok())
            .collect();
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for t in file
            .syntax()
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind() == K::Ident)
        {
            let Some(parent) = t.parent() else { continue };
            let next = t
                .next_sibling_or_token()
                .filter(|e| !e.kind().is_trivia());
            let first = t.prev_sibling_or_token().filter(|e| !e.kind().is_trivia()).is_none();
            let is_ref = match parent.kind() {
                K::TypeName => first,
                K::PathExpr => {
                    first && next.as_ref().is_some_and(|n| n.as_token().is_some_and(|x| x.text() == "=>"))
                }
                _ => false,
            };
            if !is_ref {
                continue;
            }
            // `TYPE zcl=>ty` in a type name: the class part
            let text = t.text().to_string();
            let written = text.split("=>").next().unwrap_or_default().to_string();
            let class = written.to_ascii_uppercase();
            // abaplint names classes of `TYPE zcl=>ty` in upper case
            let static_access = next
                .as_ref()
                .is_some_and(|n| n.as_token().is_some_and(|x| x.text() == "=>"));
            let written = if parent.kind() == K::TypeName && static_access {
                class.clone()
            } else {
                written
            };
            if cx.registry.find("CLAS", &class).is_none()
                || is_exception(cx, &class)
                || allow.iter().any(|r| r.is_match(&class))
            {
                continue;
            }
            let span = token_span(&t);
            if seen.insert(span) {
                found.push((span, written));
            }
        }
        for (span, class) in found {
            cx.report(span, format!("Referencing CLAS: {class}"));
        }
    }
}

declare_rule!(IntfReferencingClas);
