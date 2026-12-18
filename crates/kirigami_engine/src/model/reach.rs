//! Entry points and reachability across objects (FR-36).
//!
//! Entry points:
//! - `report` (executable program), `module_pool`, `transaction`;
//! - `rfc` (a remote-enabled function module, `REMOTE_CALL R`), on the
//!   function module and on its function group as `rfc_function`;
//! - `test`: test methods and the fixture methods of test classes
//!   (`SETUP`, `TEARDOWN`, `CLASS_SETUP`, `CLASS_TEARDOWN`), and global
//!   test classes;
//! - `interface_implementation`: the methods of an interface that is not
//!   part of the project (a framework calls them), and their class;
//! - `event_handler`: methods `FOR EVENT`;
//! - `service_binding` (`SRVB`), `http_service` (`SICF`) and
//!   `enhancement` (`ENHO`, `SXCI`) objects; what their metadata names is
//!   reached through `metadata` references.
//!
//! From the entry points the references are followed: a reached procedure
//! reaches its object and what it references; a reached object reaches what
//! its code outside procedures references, its constructors, the access
//! controls that protect it and the behavior definitions for it. A call of
//! an interface method reaches its implementations, a call of a method its
//! redefinitions in global subclasses.
//!
//! What is not reached is `unreachable`, or `unknown` when a reached
//! dynamic reference could name it (a dynamic method call or `CREATE
//! OBJECT … TYPE (name)` for classes, a dynamic `CALL FUNCTION` for
//! function modules, `SUBMIT (name)` and `PERFORM … IN PROGRAM (name)` for
//! programs). What only tests reach is `test_only`. Objects of types
//! without code or references (messages, packages, …) are `not_applicable`.

use super::refs::Reference;
use super::{ObjectFacts, ObjectKey};
use crate::run::{Parsed, Tree};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_semantic::Registry;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// The types reachability is computed for.
const APPLICABLE: &[&str] = &[
    "CLAS", "INTF", "PROG", "FUGR", "TRAN", "DDLS", "DCLS", "BDEF", "SRVD", "SRVB", "SICF", "ENHO",
    "SXCI", "TABL", "VIEW", "DTEL", "TTYP", "DOMA", "TYPE",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reachability {
    pub entry_points: Vec<EntryPoint>,
    pub unreachable_objects: Vec<ObjectKey>,
    pub unreachable_procedures: Vec<ProcedureRef>,
    pub test_only_objects: Vec<ObjectKey>,
    pub test_only_procedures: Vec<ProcedureRef>,
    pub unknown_objects: Vec<ObjectKey>,
    pub unknown_procedures: Vec<ProcedureRef>,
    /// The reached dynamic references that make targets `unknown`.
    pub dynamic_references: Vec<DynamicRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct EntryPoint {
    pub object: ObjectKey,
    pub procedure: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ProcedureRef {
    pub object: ObjectKey,
    pub procedure: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct DynamicRef {
    pub file: String,
    pub line: u32,
    /// What the reference may name: `class`, `function`, `program`, … .
    pub kind: String,
}

/// The entry point of the file's object and of its procedures.
pub(crate) fn entry_points(
    registry: &Registry,
    id: usize,
    p: &Parsed,
) -> (Option<String>, BTreeMap<String, String>) {
    let mut procs = BTreeMap::new();
    let Some(name) = &p.name else {
        return (None, procs);
    };
    let object = match name.object_type.as_str() {
        "TRAN" => Some("transaction"),
        "SRVB" => Some("service_binding"),
        "SICF" => Some("http_service"),
        "ENHO" | "SXCI" => Some("enhancement"),
        _ => None,
    };
    if let Some(o) = object {
        return (Some(o.to_string()), procs);
    }
    let info = registry.info(id);
    let mut entry = None;
    // remote-enabled function modules, from the metadata
    for f in &info.function_modules {
        if f.remote_call {
            procs.insert(
                format!("FUNCTION {}", f.name.to_ascii_uppercase()),
                "rfc".to_string(),
            );
            entry = Some("rfc_function".to_string());
        }
    }
    if name.object_type == "PROG"
        && name.is_main()
        && let Tree::Abap(parse) = &p.tree
    {
        let xml = registry
            .object_of(id)
            .and_then(|o| registry.main_xml(o))
            .map(|f| registry.info(f));
        let include = xml.is_some_and(|x| x.program_include);
        let module_pool = xml.is_some_and(|x| x.module_pool);
        let first = parse
            .syntax()
            .descendants()
            .find(|n| n.kind().is_statement() && n.kind() != K::EmptyStmt)
            .map(|n| n.kind());
        if module_pool {
            entry = Some("module_pool".into());
        } else if !include && matches!(first, Some(K::ReportStmt | K::ProgramStmt)) {
            entry = Some("report".into());
        }
    }
    let external = |intf: &str| {
        registry
            .find("INTF", intf)
            .is_none_or(|o| registry.object(o).dependency)
            && !info.interfaces.iter().any(|i| i.name.is(intf))
    };
    for c in &info.classes {
        let class = c.name.name.to_ascii_uppercase();
        if c.for_testing {
            if c.is_global {
                entry = Some("test".into());
            }
            for m in &c.methods {
                let n = m.name.name.to_ascii_uppercase();
                if m.for_testing
                    || matches!(
                        n.as_str(),
                        "SETUP" | "TEARDOWN" | "CLASS_SETUP" | "CLASS_TEARDOWN"
                    )
                {
                    procs.insert(format!("{class}=>{n}"), "test".into());
                }
            }
        }
        for m in c.methods.iter().filter(|m| m.event_handler) {
            procs.insert(
                format!("{class}=>{}", m.name.name.to_ascii_uppercase()),
                "event_handler".into(),
            );
        }
        let externals: Vec<String> = c
            .interfaces
            .iter()
            .map(|i| i.name.name.to_ascii_uppercase())
            .filter(|i| external(i))
            .collect();
        if !externals.is_empty() && c.is_global && entry.is_none() {
            entry = Some("interface_implementation".into());
        }
    }
    // the implementations name the interface methods they implement
    for imp in &info.implementations {
        let class = imp.name.name.to_ascii_uppercase();
        let implements_external = |intf: &str| {
            registry
                .info(id)
                .classes
                .iter()
                .chain(
                    registry
                        .object_of(id)
                        .into_iter()
                        .flat_map(|o| registry.files_of(o))
                        .flat_map(|(_, i)| i.classes.iter()),
                )
                .any(|c| c.name.is(&class) && c.interfaces.iter().any(|i| i.name.is(intf)))
                && external(intf)
        };
        for m in &imp.methods {
            let n = m.name.to_ascii_uppercase();
            if let Some((intf, _)) = n.split_once('~')
                && implements_external(intf)
            {
                procs
                    .entry(format!("{class}=>{n}"))
                    .or_insert_with(|| "interface_implementation".into());
            }
        }
    }
    (entry, procs)
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Item {
    Object(ObjectKey),
    Procedure(ObjectKey, String),
}

struct Graph<'a> {
    objects: &'a BTreeMap<ObjectKey, ObjectFacts>,
    /// References by source object and procedure.
    from: HashMap<(ObjectKey, Option<String>), Vec<&'a Reference>>,
    /// References that make their source reachable from their target
    /// (`protects`, `behavior_for`), by target object.
    reverse: HashMap<ObjectKey, Vec<ObjectKey>>,
    /// Procedures by name (`INTF~M`, `M`) with their object and ID.
    by_method: HashMap<String, Vec<(ObjectKey, String)>>,
    /// Global class to its superclass.
    superclass: HashMap<String, String>,
}

impl<'a> Graph<'a> {
    fn new(
        objects: &'a BTreeMap<ObjectKey, ObjectFacts>,
        references: &'a [Reference],
    ) -> Graph<'a> {
        let mut from: HashMap<(ObjectKey, Option<String>), Vec<&Reference>> = HashMap::new();
        let mut reverse: HashMap<ObjectKey, Vec<ObjectKey>> = HashMap::new();
        let mut superclass = HashMap::new();
        for r in references {
            let source = ObjectKey {
                object_type: r.from.object_type.clone(),
                name: r.from.name.clone(),
            };
            if matches!(r.edge.as_str(), "protects" | "behavior_for") {
                if let Some(t) = &r.to.object {
                    reverse.entry(t.clone()).or_default().push(source);
                }
                continue;
            }
            if r.edge == "inherits" && r.from.object_type == "CLAS" {
                superclass.insert(r.from.name.clone(), r.to.name.clone());
            }
            from.entry((source, r.from.procedure.clone()))
                .or_default()
                .push(r);
        }
        let mut by_method: HashMap<String, Vec<(ObjectKey, String)>> = HashMap::new();
        for (k, o) in objects {
            for p in &o.procedures {
                if p.kind == "method" {
                    by_method
                        .entry(p.name.clone())
                        .or_default()
                        .push((k.clone(), p.id()));
                }
            }
        }
        Graph {
            objects,
            from,
            reverse,
            by_method,
            superclass,
        }
    }

    fn has_procedure(&self, object: &ObjectKey, id: &str) -> bool {
        self.objects
            .get(object)
            .is_some_and(|o| o.procedures.iter().any(|p| p.id() == id))
    }

    fn inherits_from(&self, class: &str, ancestor: &str) -> bool {
        let mut c = class.to_string();
        for _ in 0..32 {
            match self.superclass.get(&c) {
                Some(s) if s == ancestor => return true,
                Some(s) => c = s.clone(),
                None => return false,
            }
        }
        false
    }

    /// Follows the references from the entries; the reached items and the
    /// reached dynamic references.
    fn run(&self, entries: &[Item]) -> (HashSet<Item>, Vec<&'a Reference>) {
        let mut seen: HashSet<Item> = HashSet::new();
        let mut queue: VecDeque<Item> = entries.iter().cloned().collect();
        let mut dynamic = Vec::new();
        while let Some(item) = queue.pop_front() {
            if !seen.insert(item.clone()) {
                continue;
            }
            let (object, procedure) = match &item {
                Item::Object(k) => (k.clone(), None),
                Item::Procedure(k, p) => {
                    queue.push_back(Item::Object(k.clone()));
                    (k.clone(), Some(p.clone()))
                }
            };
            if procedure.is_none() {
                if let Some(o) = self.objects.get(&object) {
                    for p in &o.procedures {
                        if matches!(p.name.as_str(), "CONSTRUCTOR" | "CLASS_CONSTRUCTOR") {
                            queue.push_back(Item::Procedure(object.clone(), p.id()));
                        }
                    }
                }
                for r in self.reverse.get(&object).into_iter().flatten() {
                    queue.push_back(Item::Object(r.clone()));
                }
            }
            for r in self
                .from
                .get(&(object.clone(), procedure.clone()))
                .into_iter()
                .flatten()
            {
                if r.dynamic {
                    dynamic.push(*r);
                    continue;
                }
                let Some(target) = &r.to.object else { continue };
                if !self.objects.contains_key(target) {
                    continue;
                }
                // a constant or static attribute reaches its object only
                let member = r.to.member.as_ref().filter(|_| r.edge != "uses_static");
                let proc_id = match (r.to.kind.as_str(), member) {
                    ("function", _) => Some(format!("FUNCTION {}", r.to.name)),
                    ("form", Some(m)) => Some(format!("FORM {m}")),
                    ("program", Some(m)) => Some(format!("FORM {m}")),
                    (_, Some(m)) => Some(format!("{}=>{m}", r.to.name)),
                    (_, None) => None,
                };
                match proc_id {
                    Some(id) if self.has_procedure(target, &id) => {
                        queue.push_back(Item::Procedure(target.clone(), id));
                    }
                    _ => queue.push_back(Item::Object(target.clone())),
                }
                if let Some(m) = member {
                    // implementations of an interface method
                    let name = format!("{}~{m}", r.to.name);
                    for (k, id) in self.by_method.get(&name).into_iter().flatten() {
                        queue.push_back(Item::Procedure(k.clone(), id.clone()));
                    }
                    // redefinitions in global subclasses
                    for (k, id) in self.by_method.get(m).into_iter().flatten() {
                        if k.object_type == "CLAS" && self.inherits_from(&k.name, &r.to.name) {
                            queue.push_back(Item::Procedure(k.clone(), id.clone()));
                        }
                    }
                }
            }
        }
        (seen, dynamic)
    }
}

/// Computes reachability and writes it into the objects.
pub(crate) fn compute(
    _registry: &Registry,
    objects: &mut BTreeMap<ObjectKey, ObjectFacts>,
    references: &[Reference],
    entry_procedures: &[(ObjectKey, String, String)],
) -> Reachability {
    let mut out = Reachability::default();
    let mut entries: Vec<(Item, bool)> = Vec::new();
    for (k, o) in objects.iter() {
        if let Some(kind) = &o.entry_point {
            out.entry_points.push(super::reach::EntryPoint {
                object: k.clone(),
                procedure: None,
                kind: kind.clone(),
            });
            entries.push((Item::Object(k.clone()), kind == "test"));
        }
    }
    for (k, id, kind) in entry_procedures {
        out.entry_points.push(EntryPoint {
            object: k.clone(),
            procedure: Some(id.clone()),
            kind: kind.clone(),
        });
        entries.push((Item::Procedure(k.clone(), id.clone()), kind == "test"));
    }
    out.entry_points.sort();
    out.entry_points.dedup();
    let (all, dynamic, production) = {
        let graph = Graph::new(objects, references);
        let all_entries: Vec<Item> = entries.iter().map(|(i, _)| i.clone()).collect();
        let prod_entries: Vec<Item> = entries
            .iter()
            .filter(|(_, test)| !test)
            .map(|(i, _)| i.clone())
            .collect();
        let (all, dynamic) = graph.run(&all_entries);
        let (production, _) = graph.run(&prod_entries);
        (all, dynamic, production)
    };
    let mut kinds: BTreeSet<String> = BTreeSet::new();
    for r in &dynamic {
        kinds.insert(r.to.kind.clone());
        out.dynamic_references.push(DynamicRef {
            file: r.file.clone(),
            line: r.line,
            kind: r.to.kind.clone(),
        });
    }
    out.dynamic_references.sort();
    out.dynamic_references.dedup();
    let unknown_type = |t: &str| match t {
        "CLAS" | "INTF" => kinds.contains("class"),
        "FUGR" => kinds.contains("function"),
        "PROG" => kinds.contains("program") || kinds.contains("form"),
        "TRAN" => kinds.contains("transaction"),
        "TABL" | "VIEW" | "DDLS" => kinds.contains("table"),
        _ => false,
    };
    let status = |item: &Item, t: &str| -> &'static str {
        if !APPLICABLE.contains(&t) {
            "not_applicable"
        } else if production.contains(item) {
            "reachable"
        } else if all.contains(item) {
            "test_only"
        } else if unknown_type(t) {
            "unknown"
        } else {
            "unreachable"
        }
    };
    let entry_by_proc: HashMap<(&ObjectKey, &str), &str> = entry_procedures
        .iter()
        .map(|(k, id, kind)| ((k, id.as_str()), kind.as_str()))
        .collect();
    for (k, o) in objects.iter_mut() {
        let s = status(&Item::Object(k.clone()), &k.object_type);
        o.reachability = s.to_string();
        match s {
            "unreachable" => out.unreachable_objects.push(k.clone()),
            "test_only" => out.test_only_objects.push(k.clone()),
            "unknown" => out.unknown_objects.push(k.clone()),
            _ => {}
        }
        for p in &mut o.procedures {
            let id = p.id();
            p.entry_point = entry_by_proc.get(&(k, id.as_str())).map(|s| s.to_string());
            let item = Item::Procedure(k.clone(), id.clone());
            let s = if !APPLICABLE.contains(&k.object_type.as_str()) {
                "not_applicable"
            } else if production.contains(&item) {
                "reachable"
            } else if all.contains(&item) {
                "test_only"
            } else if unknown_type(&k.object_type) {
                "unknown"
            } else {
                "unreachable"
            };
            p.reachability = s.to_string();
            let r = ProcedureRef {
                object: k.clone(),
                procedure: id,
            };
            match s {
                "unreachable" => out.unreachable_procedures.push(r),
                "test_only" => out.test_only_procedures.push(r),
                "unknown" => out.unknown_procedures.push(r),
                _ => {}
            }
        }
    }
    out.unreachable_procedures.sort();
    out.test_only_procedures.sort();
    out.unknown_procedures.sort();
    out
}

/// The objects that reference one of `changed`, directly or through
/// others, `changed` not included.
pub(crate) fn dependents(
    references: &[Reference],
    changed: &BTreeSet<ObjectKey>,
) -> BTreeSet<ObjectKey> {
    let mut users: HashMap<&ObjectKey, BTreeSet<ObjectKey>> = HashMap::new();
    for r in references {
        if let Some(t) = &r.to.object {
            users.entry(t).or_default().insert(ObjectKey {
                object_type: r.from.object_type.clone(),
                name: r.from.name.clone(),
            });
        }
    }
    let mut out = BTreeSet::new();
    let mut queue: VecDeque<ObjectKey> = changed.iter().cloned().collect();
    while let Some(k) = queue.pop_front() {
        for u in users.get(&k).into_iter().flatten() {
            if !changed.contains(u) && out.insert(u.clone()) {
                queue.push_back(u.clone());
            }
        }
    }
    out
}
