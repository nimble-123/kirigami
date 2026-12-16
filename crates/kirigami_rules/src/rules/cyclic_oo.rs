//! `cyclic_oo`: global classes and interfaces that refer to each other in a
//! cycle.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use kirigami_semantic::{ObjectId, Registry};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

static META: Meta = Meta {
    id: "cyclic_oo",
    title: "Cyclic OO",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports global classes and interfaces that refer to themselves through other \
                  global classes and interfaces of the project: type references, static access \
                  (`zcl_a=>`), `INTERFACES`, `INHERITING FROM`, `NEW`, `CAST`. Objects with \
                  syntax errors contribute no references; test class includes are ignored.",
    bad_example: "INTERFACE zif_a PUBLIC.\n  DATA b TYPE REF TO zif_b.\nENDINTERFACE.\n\
                  INTERFACE zif_b PUBLIC.\n  DATA a TYPE REF TO zif_a.\nENDINTERFACE.",
    good_example: "INTERFACE zif_a PUBLIC.\n  DATA b TYPE REF TO zif_b.\nENDINTERFACE.\n\
                   INTERFACE zif_b PUBLIC.\nENDINTERFACE.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "skip",
            description: "Object names to skip, in upper case.",
        },
        OptionDoc {
            name: "skip_shared_memory",
            description: "Skip classes `SHARED MEMORY ENABLED` (default true).",
        },
        OptionDoc {
            name: "skip_testclasses",
            description: "Ignore references in test class includes (default true).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CyclicOo {
    pub skip: Vec<String>,
    pub skip_shared_memory: bool,
    pub skip_testclasses: bool,
}

impl Default for CyclicOo {
    fn default() -> Self {
        CyclicOo {
            skip: Vec::new(),
            skip_shared_memory: true,
            skip_testclasses: true,
        }
    }
}

/// The global classes and interfaces of the project by name.
fn project_objects(registry: &Registry) -> HashMap<&str, ObjectId> {
    registry
        .objects()
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.dependency && matches!(o.object_type.as_str(), "CLAS" | "INTF"))
        .map(|(i, o)| (o.name.as_str(), i))
        .collect()
}

struct Graph<'r> {
    rule: &'r CyclicOo,
    registry: &'r Registry,
    objects: HashMap<&'r str, ObjectId>,
    edges: HashMap<String, Vec<String>>,
}

impl<'r> Graph<'r> {
    /// The objects `name` refers to, in order.
    fn edges(&mut self, name: &str) -> Vec<String> {
        if let Some(e) = self.edges.get(name) {
            return e.clone();
        }
        let mut out: Vec<String> = Vec::new();
        if let Some(&id) = self.objects.get(name)
            && !self.rule.skip.iter().any(|s| s == name)
        {
            let registry = self.registry;
            let object = registry.object(id);
            let shared = object.object_type == "CLAS"
                && self.rule.skip_shared_memory
                && registry
                    .files_of(id)
                    .any(|(_, i)| i.class(&object.name).is_some_and(|c| c.shared_memory));
            let errors = registry.files_of(id).any(|(_, i)| i.syntax_errors);
            if !shared && !errors {
                for (f, info) in registry.files_of(id) {
                    let test = registry
                        .name_of(f)
                        .and_then(|n| n.part.as_deref())
                        .is_some_and(|p| p == "testclasses");
                    if test && self.rule.skip_testclasses {
                        continue;
                    }
                    for r in &info.oo_refs {
                        if r != name && self.objects.contains_key(r.as_str()) && !out.contains(r) {
                            out.push(r.clone());
                        }
                    }
                }
            }
        }
        self.edges.insert(name.to_string(), out.clone());
        out
    }

    fn find_cycle(&mut self, source: &str, current: &str, previous: &mut HashSet<String>) -> Option<String> {
        for e in self.edges(current) {
            if e == source {
                return Some(e);
            }
            if previous.insert(e.clone())
                && let Some(found) = self.find_cycle(source, &e, previous)
            {
                return Some(format!("{e} -> {found}"));
            }
        }
        None
    }
}

impl Rule for CyclicOo {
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
        let Some(name) = cx.file.name else { return };
        if !name.is_main() || !matches!(name.object_type.as_str(), "CLAS" | "INTF") {
            return;
        }
        let registry = cx.registry;
        let info = registry.info(cx.file.id);
        let object = name.object_name.clone();
        let Some(span) = info
            .class(&object)
            .map(|c| c.name.span)
            .or_else(|| info.interface(&object).map(|i| i.name.span))
        else {
            return;
        };
        let mut graph = Graph {
            rule: self,
            registry,
            objects: project_objects(registry),
            edges: HashMap::new(),
        };
        let mut previous = HashSet::from([object.clone()]);
        if let Some(path) = graph.find_cycle(&object, &object, &mut previous) {
            cx.report(span, format!("Cyclic definition/usage: {object} -> {path}"));
        }
    }
}

declare_rule!(CyclicOo);
