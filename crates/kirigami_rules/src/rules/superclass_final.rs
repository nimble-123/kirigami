//! `superclass_final`: inheriting from a `FINAL` class.

use crate::util::find_global_class;
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "superclass_final",
    title: "Super class final",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports classes that inherit from a `FINAL` class. A superclass that is \
                  neither in the object nor a global class of the project or its \
                  dependencies is not reported (SAP standard classes are unknown).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuperclassFinal {}

impl Rule for SuperclassFinal {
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
        let object = registry.object_of(cx.file.id);
        let clas_main = cx
            .file
            .name
            .is_some_and(|n| n.object_type == "CLAS" && n.is_main());
        let mut out = Vec::new();
        for def in &registry.info(cx.file.id).classes {
            let Some(sup) = &def.superclass else { continue };
            let local = (!clas_main)
                .then(|| {
                    object.and_then(|o| {
                        registry.files_of(o).find_map(|(_, info)| info.class(sup))
                    })
                })
                .flatten();
            let found = local.or_else(|| find_global_class(registry, sup));
            if found.is_some_and(|f| f.is_final) {
                out.push(def.name.span);
            }
        }
        for span in out {
            cx.report(span, "Superclasses cannot be FINAL");
        }
    }
}

declare_rule!(SuperclassFinal);
