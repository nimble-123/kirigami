//! The `INCLUDE` graph of a run: which program includes which include.

use crate::registry::{FileId, Registry};
use abap_syntax::Span;
use std::collections::{HashMap, HashSet};

/// Function module `XX` includes, possibly namespaced (`LZFOOUXX`).
fn is_fm_xx(name: &str) -> bool {
    let rest = match name.strip_prefix('/') {
        Some(r) => match r.find('/') {
            Some(i) => &r[i + 1..],
            None => name,
        },
        None => name,
    };
    rest.len() > 3 && rest.starts_with('L') && rest.ends_with("XX")
}

/// The include graph, built once per run on first use.
#[derive(Debug, Clone, Default)]
pub struct IncludeGraph {
    /// Vertices: whether the file is an include (not a main program).
    vertices: HashMap<FileId, bool>,
    /// Includer files by included file.
    edges: HashMap<FileId, Vec<FileId>>,
    /// Findings at `INCLUDE` statements, by file.
    issues: HashMap<FileId, Vec<(Span, String)>>,
}

impl IncludeGraph {
    pub fn build(registry: &Registry) -> IncludeGraph {
        let mut graph = IncludeGraph::default();
        let mut by_name: HashMap<String, FileId> = HashMap::new();
        let abap_objects = || {
            registry.objects().iter().filter(|o| {
                matches!(
                    o.object_type.as_str(),
                    "PROG" | "CLAS" | "INTF" | "FUGR" | "TYPE"
                )
            })
        };
        let abap_files = |o: &crate::Object| -> Vec<FileId> {
            o.files
                .iter()
                .copied()
                .filter(|f| registry.name_of(*f).is_some_and(|n| n.language.is_abap()))
                .collect()
        };
        for o in abap_objects() {
            let files = abap_files(o);
            let main = files
                .iter()
                .copied()
                .find(|f| registry.name_of(*f).is_some_and(|n| n.is_main()));
            match o.object_type.as_str() {
                "PROG" => {
                    if let Some(f) = main {
                        let include = registry
                            .files_of(registry_id(registry, o))
                            .any(|(_, i)| i.metadata && i.program_include);
                        graph.vertices.insert(f, include);
                        by_name.insert(o.name.to_ascii_uppercase(), f);
                    }
                }
                "TYPE" => {
                    if let Some(f) = main {
                        graph.vertices.insert(f, false);
                    }
                }
                "CLAS" => {
                    for f in files {
                        graph.vertices.insert(f, false);
                    }
                }
                "FUGR" => {
                    let id = registry_id(registry, o);
                    let names: Vec<String> = registry
                        .files_of(id)
                        .filter(|(_, i)| i.metadata)
                        .flat_map(|(_, i)| i.fugr_includes.iter().cloned())
                        .collect();
                    for f in &files {
                        let part = registry
                            .name_of(*f)
                            .and_then(|n| n.part.as_deref())
                            .unwrap_or("")
                            .to_ascii_uppercase();
                        let found = names.iter().find(|i| {
                            let namespaced = i.starts_with('/') && i.contains("/L");
                            (i.starts_with('L') || namespaced)
                                && (part == i.replace('/', "#") || part == i.replace('/', "%23"))
                        });
                        if let Some(name) = found {
                            graph.vertices.insert(*f, true);
                            by_name.insert(name.to_ascii_uppercase(), *f);
                        } else if is_sapl(&part) {
                            graph.vertices.insert(*f, false);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut included: Vec<(FileId, Span, String, FileId)> = Vec::new();
        for o in abap_objects() {
            for f in abap_files(o) {
                let screen = registry
                    .name_of(f)
                    .and_then(|n| n.part.as_deref())
                    .is_some_and(|p| p.to_ascii_lowercase().starts_with("screen_"));
                if screen {
                    continue;
                }
                for inc in &registry.info(f).includes {
                    if is_fm_xx(&inc.name) {
                        continue;
                    }
                    match by_name.get(&inc.name).map(|v| (*v, graph.vertices[v])) {
                        None if !inc.if_found => graph
                            .issues
                            .entry(f)
                            .or_default()
                            .push((inc.span, format!("Include {} not found", inc.name))),
                        None => {}
                        Some((_, false)) => graph.issues.entry(f).or_default().push((
                            inc.span,
                            format!("Not possible to INCLUDE a main program, {}", inc.name),
                        )),
                        Some((v, true)) => {
                            graph.edges.entry(v).or_default().push(f);
                            included.push((f, inc.span, inc.name.clone(), v));
                        }
                    }
                }
            }
        }
        for (f, span, name, v) in included {
            if graph.is_reachable(f, v) {
                graph
                    .issues
                    .entry(f)
                    .or_default()
                    .push((span, format!("Cyclic INCLUDE, {name}")));
            }
        }
        graph
    }

    /// The files that include the file directly.
    pub fn includers(&self, file: FileId) -> &[FileId] {
        self.edges.get(&file).map_or(&[], Vec::as_slice)
    }

    /// The files of the programs a file belongs to: its main programs and
    /// everything they include, directly or not; the file itself without
    /// includers.
    pub fn program_files(&self, file: FileId) -> Vec<FileId> {
        let mut down: HashMap<FileId, Vec<FileId>> = HashMap::new();
        for (included, includers) in &self.edges {
            for i in includers {
                down.entry(*i).or_default().push(*included);
            }
        }
        let mut tops = self.mains(file);
        if tops.is_empty() {
            self.find_top(file, &mut HashSet::new(), &mut tops);
        }
        let mut seen = HashSet::new();
        let mut stack = tops;
        let mut out = Vec::new();
        while let Some(f) = stack.pop() {
            if !seen.insert(f) {
                continue;
            }
            out.push(f);
            if let Some(next) = down.get(&f) {
                stack.extend(next.iter().copied());
            }
        }
        out.sort_unstable();
        out
    }

    /// The main programs on top of a file, through its includers: the file
    /// itself if it is a main program that no one includes.
    pub fn mains(&self, file: FileId) -> Vec<FileId> {
        let mut tops = Vec::new();
        self.find_top(file, &mut HashSet::new(), &mut tops);
        tops.retain(|t| self.vertices.get(t) == Some(&false));
        tops
    }

    /// The findings at the `INCLUDE` statements of a file.
    pub fn issues(&self, file: FileId) -> &[(Span, String)] {
        self.issues.get(&file).map_or(&[], Vec::as_slice)
    }

    /// Whether the file is an include that no main program includes,
    /// directly or through other includes.
    pub fn is_unused_include(&self, file: FileId) -> bool {
        if self.vertices.get(&file) != Some(&true) {
            return false;
        }
        let mut tops = Vec::new();
        self.find_top(file, &mut HashSet::new(), &mut tops);
        !tops.iter().any(|t| self.vertices.get(t) == Some(&false))
    }

    fn find_top(&self, file: FileId, path: &mut HashSet<FileId>, out: &mut Vec<FileId>) {
        path.insert(file);
        let before = out.len();
        for to in self.edges.get(&file).into_iter().flatten() {
            if !path.contains(to) {
                self.find_top(*to, path, out);
            }
        }
        path.remove(&file);
        if out.len() == before && self.vertices.contains_key(&file) {
            out.push(file);
        }
    }

    /// Whether `to` is reachable from `from` along the edges; `from` counts.
    fn is_reachable(&self, from: FileId, to: FileId) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![from];
        while let Some(current) = stack.pop() {
            if current == to {
                return true;
            }
            if seen.insert(current) {
                stack.extend(self.edges.get(&current).into_iter().flatten());
            }
        }
        false
    }
}

fn is_sapl(part: &str) -> bool {
    let rest = match part.strip_prefix('#') {
        Some(r) => r.find('#').map_or(part, |i| &r[i + 1..]),
        None => part,
    };
    rest.starts_with("SAPL")
}

fn registry_id(registry: &Registry, o: &crate::Object) -> crate::ObjectId {
    registry
        .find(&o.object_type, &o.name)
        .expect("object of the registry")
}
