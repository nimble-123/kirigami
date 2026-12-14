//! `implement_methods`: abstract methods and methods of interfaces that a
//! class must implement, or must not.

use crate::{Context, Fix, Group, Interests, Meta, Rule, Source, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use kirigami_semantic::info::{ClassDef, ClassImpl, Implementing, InterfaceDef, MethodDef};
use kirigami_semantic::{FileId, ObjectId, Registry};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "implement_methods",
    title: "Implement methods",
    group: Group::Syntax,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Checks that a class implements its methods and the methods of its \
                  interfaces, and does not implement abstract ones. Interfaces and super \
                  classes that are neither in the project nor in its dependencies are not \
                  reported. Includes are only checked with their main program.",
    bad_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\nENDCLASS.",
    good_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD run.\n  ENDMETHOD.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImplementMethods {}

/// A class found for a name: its definition and, if there is one, its
/// implementation with the file it is in.
struct Found<'r> {
    def: &'r ClassDef,
    imp: Option<(FileId, &'r ClassImpl)>,
}

/// A method an interface asks for, with the interface that declares it.
struct Wanted<'r> {
    interface: String,
    method: &'r MethodDef,
}

struct Lookup<'r> {
    registry: &'r Registry,
    object: ObjectId,
}

impl<'r> Lookup<'r> {
    fn implementation(&self, object: ObjectId, name: &str) -> Option<(FileId, &'r ClassImpl)> {
        self.registry
            .files_of(object)
            .find_map(|(f, info)| info.implementation(name).map(|i| (f, i)))
    }

    fn definition(&self, object: ObjectId, name: &str) -> Option<&'r ClassDef> {
        self.registry
            .files_of(object)
            .find_map(|(_, info)| info.class(name))
    }

    /// A local interface of the object, else the global one.
    fn interface(&self, name: &str) -> Option<&'r InterfaceDef> {
        let local = self
            .registry
            .files_of(self.object)
            .find_map(|(_, info)| info.interface(name));
        local.or_else(|| {
            let global = self.registry.find("INTF", name)?;
            self.registry
                .files_of(global)
                .find_map(|(_, info)| info.interface(name))
        })
    }

    /// A local class of the object with its implementation, else the
    /// global one.
    fn class(&self, name: &str) -> Option<Found<'r>> {
        if let Some(def) = self.definition(self.object, name)
            && let Some(imp) = self.implementation(self.object, name)
        {
            return Some(Found {
                def,
                imp: Some(imp),
            });
        }
        let global = self.registry.find("CLAS", name)?;
        let def = self.definition(global, name)?;
        Some(Found {
            def,
            imp: self.implementation(global, name),
        })
    }

    /// The alias for a component, in the class or one of its super classes.
    fn alias(&self, def: &'r ClassDef, component: &str) -> Option<String> {
        let mut seen = HashSet::new();
        let mut current = Some(def);
        while let Some(c) = current {
            if !seen.insert(c.name.name.to_ascii_uppercase()) {
                break;
            }
            if let Some(a) = c
                .aliases
                .iter()
                .find(|a| a.component.eq_ignore_ascii_case(component))
            {
                return Some(a.name.clone());
            }
            current = c
                .superclass
                .as_deref()
                .and_then(|s| self.class(s))
                .map(|f| f.def);
        }
        None
    }

    /// The methods of an interface and of the interfaces it includes.
    fn interface_methods(&self, idef: &'r InterfaceDef) -> Vec<Wanted<'r>> {
        let mut out: Vec<Wanted<'r>> = idef
            .methods
            .iter()
            .map(|m| Wanted {
                interface: idef.name.name.clone(),
                method: m,
            })
            .collect();
        for sub in &idef.interfaces {
            if let Some(sdef) = self.interface(sub) {
                out.extend(sdef.methods.iter().map(|m| Wanted {
                    interface: sdef.name.name.clone(),
                    method: m,
                }));
            }
        }
        out
    }

    fn is_abstract(&self, m: &Wanted<'_>, imp: &Implementing, def: &'r ClassDef, depth: usize) -> bool {
        if imp
            .abstract_methods
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&m.method.name.name))
        {
            return true;
        }
        if depth > 50 {
            return false;
        }
        let Some(sup) = def.superclass.as_deref().and_then(|s| self.class(s)) else {
            return false;
        };
        match sup.def.interfaces.iter().find(|i| i.name.is(&m.interface)) {
            Some(i) => self.is_abstract(m, i, sup.def, depth + 1),
            None => false,
        }
    }

    fn implements(imp: &ClassImpl, name: &str) -> bool {
        imp.methods.iter().any(|m| m.is(name))
    }

    fn is_implemented(
        &self,
        m: &Wanted<'_>,
        def: &'r ClassDef,
        imp: Option<&'r ClassImpl>,
        depth: usize,
    ) -> bool {
        let Some(imp) = imp else { return false };
        let name = format!("{}~{}", m.interface, m.method.name.name);
        if Self::implements(imp, &name) {
            return true;
        }
        if let Some(alias) = self.alias(def, &name)
            && Self::implements(imp, &alias)
        {
            return true;
        }
        if let Some(sup) = def.superclass.as_deref()
            && depth < 50
        {
            match self.class(sup) {
                Some(found) => {
                    if self.is_implemented(m, found.def, found.imp.map(|(_, i)| i), depth + 1) {
                        return true;
                    }
                }
                // an unknown super class may implement it
                None => return true,
            }
        }
        for i in &def.interfaces {
            let Some(idef) = self.interface(&i.name.name) else {
                continue;
            };
            let via_alias = idef.aliases.iter().any(|a| {
                a.component.eq_ignore_ascii_case(&name)
                    && Self::implements(imp, &format!("{}~{}", idef.name.name, a.name))
            });
            if via_alias {
                return true;
            }
        }
        false
    }
}

fn method_stub(imp: &ClassImpl, name: &str) -> Fix {
    Fix::safe(
        format!("Add METHOD {}", name.to_ascii_lowercase()),
        vec![TextEdit::insert(
            imp.header_end,
            format!(
                "\n  METHOD {}.\n    RETURN. \" todo, implement method\n  ENDMETHOD.",
                name.to_ascii_lowercase()
            ),
        )],
    )
}

impl Rule for ImplementMethods {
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
        if let Source::Abap(parse) = cx.file.source
            && !parse.errors().is_empty()
        {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else {
            return;
        };
        let include = registry.object(object).object_type == "PROG"
            && registry.files_of(object).any(|(_, i)| i.program_include);
        if include {
            return;
        }
        let lookup = Lookup { registry, object };
        let info = registry.info(cx.file.id);
        for def in &info.classes {
            let imp = lookup.implementation(object, &def.name.name);
            self.check_class(&lookup, def, imp, cx);
            self.check_interfaces(&lookup, def, imp, cx);
        }
    }
}

impl ImplementMethods {
    fn check_class(
        &self,
        lookup: &Lookup<'_>,
        def: &ClassDef,
        imp: Option<(FileId, &ClassImpl)>,
        cx: &mut Context<'_>,
    ) {
        for md in &def.methods {
            let name = &md.name.name;
            let mut found = imp.and_then(|(f, i)| i.methods.iter().find(|m| m.is(name)).map(|m| (f, m)));
            if found.is_none()
                && name.contains('~')
                && let Some(alias) = lookup.alias(def, name)
            {
                found = imp.and_then(|(f, i)| i.methods.iter().find(|m| m.is(&alias)).map(|m| (f, m)));
            }
            if md.is_abstract {
                if let Some((file, m)) = found {
                    cx.report_in(
                        file,
                        m.span,
                        format!("Do not implement abstract method \"{name}\""),
                        None,
                    );
                }
                if def.is_abstract {
                    continue;
                }
                cx.report(
                    md.name.span,
                    format!("Abstract methods can only be defined in abstract classes, {name}"),
                );
                break;
            }
            match imp {
                None => cx.report(
                    def.name.span,
                    format!("Class implementation for \"{}\" not found", def.name.name),
                ),
                Some((file, i)) if found.is_none() => cx.report_in(
                    file,
                    i.name.span,
                    format!("Implement method \"{name}\""),
                    Some(method_stub(i, name)),
                ),
                Some(_) => {}
            }
        }
    }

    fn check_interfaces(
        &self,
        lookup: &Lookup<'_>,
        def: &ClassDef,
        imp: Option<(FileId, &ClassImpl)>,
        cx: &mut Context<'_>,
    ) {
        let mut checked = HashSet::new();
        for implementing in &def.interfaces {
            if implementing.partial || implementing.all_abstract {
                continue;
            }
            // unknown interfaces are tolerated (FR-06)
            let Some(idef) = lookup.interface(&implementing.name.name) else {
                continue;
            };
            for m in lookup.interface_methods(idef) {
                let key = format!("{}~{}", m.interface, m.method.name.name).to_ascii_uppercase();
                if !checked.insert(key) {
                    continue;
                }
                if m.method.default_ignore || m.method.default_fail {
                    continue;
                }
                if def.is_abstract && lookup.is_abstract(&m, implementing, def, 0) {
                    continue;
                }
                if lookup.is_implemented(&m, def, imp.map(|(_, i)| i), 0) {
                    continue;
                }
                let message = format!(
                    "Implement method \"{}\" from interface \"{}\"",
                    m.method.name.name, m.interface
                );
                match imp {
                    Some((file, i)) => {
                        let full = format!("{}~{}", m.interface, m.method.name.name);
                        cx.report_in(file, i.name.span, message, Some(method_stub(i, &full)));
                    }
                    None => cx.report(def.name.span, message),
                }
            }
        }
    }
}

declare_rule!(ImplementMethods);
