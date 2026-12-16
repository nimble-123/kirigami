//! Resolves typings and data objects to [`Type`]s: built-in types, local
//! and global types of programs, classes and interfaces, type pools and the
//! dictionary. Names that cannot be found are void outside the error
//! namespace and unknown inside it.

use crate::ddic::Ddic;
use crate::registry::{FileId, Registry};
use crate::symbols::{Context, Decl, DeclKind, Owner, Place};
use crate::typeref::{StructPart, TypeRef};
use crate::types::{self, Component, TableKey, TableKind, TableType, Type};
use std::cell::RefCell;
use std::collections::HashMap;

const MAX_DEPTH: usize = 32;

/// The abaplint built-in types of type pool `ABAP` and others that every
/// program sees.
fn builtin_named(name: &str) -> Option<Type> {
    Some(match name {
        "ABAP_BOOL" | "BOOLEAN" | "BOOLE_D" | "XFELD" | "FLAG" | "CHAR1" => Type::Char(1),
        "ABAP_ENCODING" => Type::Char(20),
        "ABAP_CHAR1" => Type::Char(1),
        "SYST" | "SY" => Type::void("SYST"),
        _ => return None,
    })
}

/// A class or interface as the typing sees it.
#[derive(Debug, Clone)]
pub struct ClassInfo {
    /// In upper case.
    pub name: String,
    pub interface: bool,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    /// The files that declare its members.
    pub files: Vec<FileId>,
}

/// Resolves types for one file.
pub struct Typer<'r> {
    pub registry: &'r Registry,
    pub ddic: Ddic<'r>,
    /// The files that share local types and data with the file.
    pub files: Vec<FileId>,
    depth: RefCell<usize>,
    cache: RefCell<HashMap<(Place, String), Type>>,
}

impl<'r> Typer<'r> {
    pub fn new(
        registry: &'r Registry,
        file: FileId,
        in_error_namespace: &'r dyn Fn(&str) -> bool,
    ) -> Typer<'r> {
        Typer {
            registry,
            ddic: Ddic::new(registry, in_error_namespace),
            files: crate::symbols::closure(registry, file),
            depth: RefCell::new(0),
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn missing(&self, name: &str) -> Type {
        if self.ddic.in_error_namespace(name) {
            Type::unknown(format!("{name} not found, lookup"))
        } else {
            Type::void(name)
        }
    }

    fn enter(&self) -> bool {
        let mut d = self.depth.borrow_mut();
        if *d > MAX_DEPTH {
            return false;
        }
        *d += 1;
        true
    }

    fn leave(&self) {
        *self.depth.borrow_mut() -= 1;
    }

    /// The declarations of the file closure.
    fn decls(&self) -> impl Iterator<Item = (FileId, &'r Decl)> + '_ {
        self.files.iter().flat_map(|f| {
            self.registry
                .info(*f)
                .symbols
                .decls
                .iter()
                .map(move |d| (*f, d))
        })
    }

    /// A class or interface by name: local in the closure or global.
    pub fn class(&self, name: &str) -> Option<ClassInfo> {
        let upper = name.to_ascii_uppercase();
        let from_files = |files: &[FileId]| -> Option<ClassInfo> {
            for f in files {
                let info = self.registry.info(*f);
                if let Some(c) = info.class(&upper) {
                    return Some(ClassInfo {
                        name: upper.clone(),
                        interface: false,
                        superclass: c.superclass.as_ref().map(|s| s.to_ascii_uppercase()),
                        interfaces: c
                            .interfaces
                            .iter()
                            .map(|i| i.name.name.to_ascii_uppercase())
                            .collect(),
                        files: files.to_vec(),
                    });
                }
                if let Some(i) = info.interface(&upper) {
                    return Some(ClassInfo {
                        name: upper.clone(),
                        interface: true,
                        superclass: None,
                        interfaces: i
                            .interfaces
                            .iter()
                            .map(|n| n.to_ascii_uppercase())
                            .collect(),
                        files: files.to_vec(),
                    });
                }
            }
            None
        };
        if let Some(c) = from_files(&self.files) {
            return Some(c);
        }
        for t in ["CLAS", "INTF"] {
            if let Some(id) = self.registry.find(t, &upper) {
                let files: Vec<FileId> = self
                    .registry
                    .object(id)
                    .files
                    .iter()
                    .copied()
                    .filter(|f| {
                        self.registry
                            .name_of(*f)
                            .is_some_and(|n| n.language.is_abap())
                    })
                    .collect();
                if let Some(c) = from_files(&files) {
                    return Some(c);
                }
            }
        }
        None
    }

    /// The members (attributes, types, method parameters) declared for a
    /// class or interface.
    fn members<'a>(
        &'a self,
        class: &'a ClassInfo,
    ) -> impl Iterator<Item = (FileId, &'r Decl)> + 'a {
        class.files.iter().flat_map(move |f| {
            self.registry
                .info(*f)
                .symbols
                .decls
                .iter()
                .filter(
                    move |d| matches!(&d.owner, Owner::Member { class: c, .. } if *c == class.name),
                )
                .map(move |d| (*f, d))
        })
    }

    /// The class and its superclasses, nearest first.
    pub fn lineage(&self, name: &str) -> Vec<ClassInfo> {
        let mut out: Vec<ClassInfo> = Vec::new();
        let mut next = Some(name.to_ascii_uppercase());
        while let Some(n) = next.take() {
            if out.iter().any(|c| c.name == n) || out.len() > 32 {
                break;
            }
            let Some(c) = self.class(&n) else { break };
            next = c.superclass.clone();
            out.push(c);
        }
        out
    }

    /// The interfaces of a class or interface, also those of its
    /// superclasses and included interfaces.
    pub fn all_interfaces(&self, name: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut todo: Vec<String> = Vec::new();
        for c in self.lineage(name) {
            if c.interface {
                todo.push(c.name.clone());
            }
            todo.extend(c.interfaces.iter().cloned());
        }
        while let Some(i) = todo.pop() {
            if out.contains(&i) || out.len() > 64 {
                continue;
            }
            if let Some(c) = self.class(&i) {
                todo.extend(c.interfaces.iter().cloned());
            }
            out.push(i);
        }
        out
    }

    /// A member declaration of a class, its superclasses or (for `zif~x`)
    /// interfaces: `name` may be `ZIF~X`.
    pub fn member(&self, class: &str, name: &str, types: bool) -> Option<(FileId, &'r Decl)> {
        let name = name.to_ascii_uppercase();
        if let Some((intf, rest)) = name.split_once('~') {
            return self.member(intf, rest, types);
        }
        let matches = |d: &Decl| {
            d.name == name
                && (d.kind == DeclKind::Type) == types
                && matches!(&d.owner, Owner::Member { method: None, .. })
        };
        for c in self.lineage(class) {
            if let Some(found) = self.members(&c).find(|(_, d)| matches(d)) {
                return Some(found);
            }
            if c.interface {
                for i in &c.interfaces {
                    if let Some(found) = self.member(i, &name, types) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    /// The parameters of a method of a class or interface, also inherited
    /// or of an interface (`ZIF~M`); aliases are not followed.
    pub fn method_parameters(&self, class: &str, method: &str) -> Option<Vec<(FileId, &'r Decl)>> {
        let method = method.to_ascii_uppercase();
        if let Some((intf, rest)) = method.split_once('~') {
            return self.method_parameters(intf, rest);
        }
        for c in self.lineage(class) {
            let found: Vec<_> = self
                .members(&c)
                .filter(|(_, d)| {
                    matches!(&d.owner, Owner::Member { method: Some(m), .. } if *m == method)
                })
                .collect();
            if !found.is_empty() || self.defines_method(&c, &method) {
                return Some(found);
            }
        }
        None
    }

    fn defines_method(&self, class: &ClassInfo, method: &str) -> bool {
        class.files.iter().any(|f| {
            let info = self.registry.info(*f);
            info.class(&class.name)
                .map(|c| c.methods.iter().any(|m| m.name.is(method)))
                .or_else(|| {
                    info.interface(&class.name)
                        .map(|i| i.methods.iter().any(|m| m.name.is(method)))
                })
                .unwrap_or(false)
        })
    }

    /// The definition of a method in a class, its superclasses or
    /// interfaces (`ZIF~M`), with the name of the class or interface
    /// that defines it.
    pub fn method_def(
        &self,
        class: &str,
        method: &str,
    ) -> Option<(String, crate::info::MethodDef)> {
        let method = method.to_ascii_uppercase();
        if let Some((intf, rest)) = method.split_once('~') {
            return self.method_def(intf, rest);
        }
        for c in self.lineage(class) {
            for f in &c.files {
                let info = self.registry.info(*f);
                let methods = info
                    .class(&c.name)
                    .map(|d| &d.methods)
                    .or_else(|| info.interface(&c.name).map(|i| &i.methods));
                // a redefinition has the parameters of the superclass
                if let Some(m) =
                    methods.and_then(|ms| ms.iter().find(|m| m.name.is(&method) && !m.redefinition))
                {
                    return Some((c.name.clone(), m.clone()));
                }
                let aliases = info
                    .class(&c.name)
                    .map(|d| &d.aliases)
                    .or_else(|| info.interface(&c.name).map(|i| &i.aliases));
                if let Some(a) =
                    aliases.and_then(|a| a.iter().find(|a| a.name.eq_ignore_ascii_case(&method)))
                    && a.component.contains('~')
                {
                    return self.method_def(class, &a.component.to_ascii_uppercase());
                }
            }
        }
        None
    }

    /// The type of the `RETURNING` parameter of a method.
    pub fn returning(&self, class: &str, method: &str) -> Option<Type> {
        let params = self.method_parameters(class, method)?;
        let (_, d) = params.into_iter().find(|(_, d)| d.returning)?;
        Some(self.decl_type(d))
    }

    /// The type of a declaration with a typing.
    pub fn decl_type(&self, d: &Decl) -> Type {
        match &d.typing {
            Some(t) => self.resolve(t, &d.place),
            None => Type::void("inline"),
        }
    }

    /// Resolves a typing at a place.
    pub fn resolve(&self, t: &TypeRef, place: &Place) -> Type {
        if !self.enter() {
            return Type::unknown("too deep");
        }
        let out = self.resolve_inner(t, place);
        self.leave();
        out
    }

    fn resolve_inner(&self, t: &TypeRef, place: &Place) -> Type {
        match t {
            TypeRef::Type {
                name,
                length,
                decimals,
            } => {
                if let Some(b) = types::builtin_declared(name, *length, *decimals) {
                    return b;
                }
                self.type_name(name, place)
            }
            TypeRef::Like(name) => self
                .variable_type(name, place)
                .unwrap_or_else(|| self.type_name(name, place)),
            TypeRef::LineOf(inner) => match self.resolve(inner, place) {
                Type::Table(t) => t.row.clone(),
                other @ (Type::Void(_) | Type::Unknown(_)) => other,
                _ => Type::unknown("not a table"),
            },
            TypeRef::RefTo(inner) => match &**inner {
                TypeRef::Type { name, .. } if name == "DATA" => Type::data_ref(Type::Data),
                TypeRef::Type { name, .. } if name == "OBJECT" => Type::GenericObjectRef,
                TypeRef::Type { name, .. } if !name.contains("=>") && !name.contains('-') => {
                    if self.class(name).is_some() {
                        return Type::object_ref(name);
                    }
                    match self.type_name(name, place) {
                        Type::Void(_) => Type::void(name),
                        Type::Unknown(_) => Type::unknown(format!(
                            "REF, unable to resolve {}",
                            name.to_ascii_lowercase()
                        )),
                        ty => Type::data_ref(ty),
                    }
                }
                other => Type::data_ref(self.resolve(other, place)),
            },
            TypeRef::Table {
                row,
                kind,
                key,
                range,
                header_line,
            } => {
                let row = self.resolve(row, place);
                let row = if *range {
                    Type::structure(vec![
                        Component {
                            name: "SIGN".into(),
                            ty: Type::Char(1),
                        },
                        Component {
                            name: "OPTION".into(),
                            ty: Type::Char(2),
                        },
                        Component {
                            name: "LOW".into(),
                            ty: row.clone(),
                        },
                        Component {
                            name: "HIGH".into(),
                            ty: row,
                        },
                    ])
                } else {
                    row
                };
                Type::table(TableType {
                    row,
                    kind: *kind,
                    key: key.clone(),
                    secondary: Vec::new(),
                    header_line: *header_line,
                    range: *range,
                })
            }
            TypeRef::GenericTable(kind) => Type::table(TableType {
                row: Type::Any,
                kind: if *kind == TableKind::Standard {
                    TableKind::Standard
                } else {
                    *kind
                },
                key: TableKey::Default,
                secondary: Vec::new(),
                header_line: false,
                range: false,
            }),
            TypeRef::Structure(parts) => {
                let mut components = Vec::new();
                for p in parts {
                    match p {
                        StructPart::Component(n, t) => components.push(Component {
                            name: n.clone(),
                            ty: self.resolve(t, place),
                        }),
                        StructPart::Include {
                            typing,
                            suffix,
                            group,
                        } => {
                            let inc = self.resolve(typing, place);
                            match &inc {
                                Type::Structure(c) => {
                                    if let Some(g) = group {
                                        components.push(Component {
                                            name: g.clone(),
                                            ty: inc.clone(),
                                        });
                                    }
                                    for c in c.iter() {
                                        components.push(Component {
                                            name: format!("{}{suffix}", c.name),
                                            ty: c.ty.clone(),
                                        });
                                    }
                                }
                                other => return other.clone(),
                            }
                        }
                    }
                }
                Type::structure(components)
            }
            TypeRef::Default { length } => Type::Char(length.unwrap_or(1)),
            TypeRef::Enum(n) => Type::Enum(n.as_str().into()),
            TypeRef::Unknown => Type::void("unreadable"),
        }
    }

    /// Resolves a type name as written (`ty`, `zcl=>ty`, `ztab-field`).
    pub fn type_name(&self, name: &str, place: &Place) -> Type {
        let upper = name.to_ascii_uppercase();
        let key = (place.clone(), format!("T {upper}"));
        if let Some(t) = self.cache.borrow().get(&key) {
            return t.clone();
        }
        let out = self.type_name_uncached(&upper, place);
        self.cache.borrow_mut().insert(key, out.clone());
        out
    }

    fn type_name_uncached(&self, name: &str, place: &Place) -> Type {
        if let Some(b) = types::builtin(name, None, None) {
            return b;
        }
        // CDS entities and their associations: kirigami does not derive
        // types from CDS
        if name.contains('\\') || name.contains('~') || self.is_cds_entity(name) {
            return Type::void(name);
        }
        // `TYPE ref->attr`: the type of an attribute through a reference
        if let Some((base, member)) = name.split_once("->") {
            return match self.variable_type(base, place) {
                Some(Type::ObjectRef(c)) => match self.member(&c, member, false) {
                    Some((_, d)) => self.decl_type(d),
                    None => Type::void(name),
                },
                _ => Type::void(name),
            };
        }
        // components of a structured type
        if let Some((base, rest)) = split_dash(name) {
            let mut ty = self.type_name(base, place);
            if matches!(ty, Type::Unknown(_) | Type::Void(_)) {
                // `ztab-field` of a data object (`TYPE` of a variable's
                // component)
                if let Some(v) = self.variable_type(base, place) {
                    ty = v;
                }
            }
            for c in rest.split('-') {
                ty = match &ty {
                    Type::Structure(_) => ty.component(c).cloned().unwrap_or_else(|| {
                        Type::unknown(format!(
                            "Component \"{}\" not found",
                            c.to_ascii_lowercase()
                        ))
                    }),
                    Type::Void(_) | Type::Unknown(_) => return ty,
                    _ => return Type::unknown(format!("{name} not a structure")),
                };
            }
            return ty;
        }
        if let Some((class, member)) = name.split_once("=>") {
            if self.class(class).is_none() {
                return if self.ddic.in_error_namespace(class) {
                    Type::unknown(format!("Could not resolve top {class}, resolveTypeChain"))
                } else {
                    Type::void(class)
                };
            }
            return match self.member(class, member, true) {
                Some((_, d)) => self.decl_type(d),
                None => {
                    // a type of an interface via an alias is not followed
                    if self.class(class).is_some_and(|c| {
                        c.files.iter().all(|f| {
                            self.registry
                                .object_of(*f)
                                .is_some_and(|o| self.registry.object(o).dependency)
                        })
                    }) {
                        Type::void(name)
                    } else {
                        Type::unknown(format!("Type {name} not found"))
                    }
                }
            };
        }
        // local types: procedure, class (with superclasses), program
        if let Some(d) = self.local(name, place, true) {
            return self.decl_type(d);
        }
        if let Some(b) = builtin_named(name) {
            return b;
        }
        // type pools
        if let Some(t) = self.type_pool_type(name) {
            return t;
        }
        if let Some(t) = self.ddic.lookup_no_void(name) {
            return t;
        }
        if self.class(name).is_some() {
            // `TYPE zcl_class` is no data type
            return Type::unknown(format!("{name} is a class, not a type"));
        }
        self.missing(name)
    }

    /// Whether a name is a CDS entity of the project: a data definition
    /// (DDLS) or an abstract or custom entity of that name.
    fn is_cds_entity(&self, name: &str) -> bool {
        ["DDLS", "DRTY", "DDLX", "BDEF"]
            .iter()
            .any(|t| self.registry.find(t, name).is_some())
    }

    fn type_pool_type(&self, name: &str) -> Option<Type> {
        let (pool, _) = name.split_once('_')?;
        let id = self.registry.find("TYPE", pool)?;
        for f in self.registry.object(id).files.clone() {
            let info = self.registry.info(f);
            if let Some(d) =
                info.symbols.decls.iter().find(|d| {
                    d.kind == DeclKind::Type && d.name == name && d.owner == Owner::Global
                })
            {
                return Some(self.decl_type(d));
            }
        }
        None
    }

    /// A declaration visible at the place: of the procedure, of the class
    /// and its superclasses, of the program.
    fn local(&self, name: &str, place: &Place, types: bool) -> Option<&'r Decl> {
        let wanted = |d: &Decl| d.name == name && (d.kind == DeclKind::Type) == types;
        if place.procedure.is_some()
            && let Some((_, d)) = self
                .decls()
                .find(|(_, d)| wanted(d) && d.place == *place && d.owner == Owner::Local)
        {
            return Some(d);
        }
        // the parameters of the method
        if let (Context::Class(c), Some(m)) = (&place.context, &place.procedure)
            && !types
            && let Some(params) = self.method_parameters(c, m)
            && let Some((_, d)) = params
                .into_iter()
                .find(|(_, d)| d.name == name || (d.returning && name == crate::symbols::RETURNING))
        {
            return Some(d);
        }
        // the parameters of a form or function module are local
        match &place.context {
            Context::Class(c) | Context::Interface(c) => {
                if let Some((_, d)) = self.member(c, name, types) {
                    return Some(d);
                }
            }
            Context::Program => {}
        }
        self.decls()
            .find(|(_, d)| wanted(d) && d.owner == Owner::Global)
            .map(|(_, d)| d)
    }

    /// The type of a data object as written in `LIKE` (`x`, `x-comp`,
    /// `zcl=>attr`), `None` if it cannot be found.
    pub fn variable_type(&self, name: &str, place: &Place) -> Option<Type> {
        let upper = name.to_ascii_uppercase();
        let key = (place.clone(), format!("V {upper}"));
        if let Some(t) = self.cache.borrow().get(&key) {
            return Some(t.clone());
        }
        let out = self.variable_type_uncached(&upper, place)?;
        self.cache.borrow_mut().insert(key, out.clone());
        Some(out)
    }

    fn variable_type_uncached(&self, name: &str, place: &Place) -> Option<Type> {
        if let Some((base, rest)) = split_dash(name) {
            let mut ty = self.variable_type(base, place)?;
            for c in rest.split('-') {
                ty = match &ty {
                    Type::Structure(_) => ty.component(c).cloned()?,
                    Type::Table(t) if t.header_line => t.row.component(c).cloned()?,
                    Type::Void(_) | Type::Unknown(_) => return Some(ty),
                    _ => return None,
                };
            }
            return Some(ty);
        }
        if let Some((class, member)) = name.split_once("=>") {
            let (_, d) = self.member(class, member, false)?;
            return Some(self.decl_type(d));
        }
        if name == "ME" {
            return match &place.context {
                Context::Class(c) => Some(Type::object_ref(c)),
                _ => None,
            };
        }
        if name == "SY" || name == "SYST" {
            return Some(Type::void("SYST"));
        }
        let d = self.local(name, place, false)?;
        Some(self.decl_type(d))
    }
}

/// `a-b-c` as `a` and `b-c`; names with `=>` keep it in the base.
fn split_dash(name: &str) -> Option<(&str, &str)> {
    let start = name.rfind("=>").map_or(0, |i| i + 2);
    let tail = &name[start..];
    let i = tail.find('-')?;
    if i == 0 {
        return None;
    }
    Some((&name[..start + i], &tail[i + 1..]))
}
