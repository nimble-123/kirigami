//! `global_class`: the classes and interfaces of class and interface pools
//! match their object.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "global_class",
    title: "Global class checks",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks that global classes and interfaces are in their own object and \
                  files: the main file defines the class or interface of the object as \
                  `PUBLIC`, other objects define no global class, names match, and a \
                  global class `FOR TESTING` has category 05 in the metadata (and only then).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlobalClass {}

impl Rule for GlobalClass {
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
        let obj = registry.object(object);
        let is_clas = obj.object_type == "CLAS";
        let is_intf = obj.object_type == "INTF";
        let main = cx.file.name.is_some_and(|n| n.is_main());
        let clas_main = is_clas && main;
        let intf_main = is_intf && main;
        let category = registry
            .files_of(object)
            .find_map(|(_, i)| i.class_category.clone());
        let info = registry.info(cx.file.id);
        let mut out = Vec::new();
        for def in &info.classes {
            if !def.is_global && clas_main {
                out.push((def.name.span, "Global classes must be global"));
            }
            if def.is_global && is_clas && !def.name.is(&obj.name) {
                out.push((def.name.span, "Class definition name must match filename"));
            }
            if def.is_global && !is_clas {
                out.push((def.name.span, "Class must be local"));
            }
            if def.is_global && is_clas {
                let test = category.as_deref() == Some("05");
                if def.for_testing && !test {
                    out.push((
                        def.name.span,
                        "Class is marked as FOR TESTING, but CATEGORY is not 05 in the XML",
                    ));
                } else if !def.for_testing && test {
                    out.push((
                        def.name.span,
                        "Class has CATEGORY 05 in the XML, but is not marked as FOR TESTING",
                    ));
                }
            }
        }
        if clas_main {
            for imp in info.implementations.iter().filter(|i| !i.name.is(&obj.name)) {
                out.push((imp.name.span, "Class implementation name must match filename"));
            }
        }
        if intf_main {
            for intf in &info.interfaces {
                if !intf.name.is(&obj.name) {
                    out.push((intf.name.span, "Interface implementation name must match filename"));
                }
            }
            for intf in info.interfaces.iter().filter(|i| !i.is_global) {
                out.push((intf.name.span, "Global interface must be global"));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(GlobalClass);
