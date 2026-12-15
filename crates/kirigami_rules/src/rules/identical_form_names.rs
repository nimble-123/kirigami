//! `identical_form_names`: two forms of one object with the same name.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "identical_form_names",
    title: "Identical FORM names",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports a form whose name an earlier form of the same object already has, \
                  in this or an earlier file of the object.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IdenticalFormNames {}

impl Rule for IdenticalFormNames {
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
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (id, info) in registry.files_of(object) {
            for form in &info.forms {
                let name = form.name.to_ascii_uppercase();
                if !seen.insert(name.clone()) && id == cx.file.id {
                    out.push((form.span, format!("Identical FORM Names: \"{name}\"")));
                }
            }
            if id == cx.file.id {
                break;
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(IdenticalFormNames);
