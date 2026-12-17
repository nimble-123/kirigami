//! Packages from abapGit's folders (FR-36): every folder with a
//! `package.devc.xml` is a package, its parent the nearest folder above
//! with one. abapGit does not store the name of a package; with the
//! folder logic `FULL` (from `.abapgit.xml` in the root) it is the folder
//! name, with `PREFIX` (the default) the name of the parent and the
//! folder name joined by `_`, which needs the name of the topmost package
//! (`--root-package`).

use super::facts::FileFacts;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Package {
    /// The folder, relative to the root, with `/`; empty for the root.
    pub id: String,
    pub name: Option<String>,
    /// `CTEXT` of `package.devc.xml`.
    pub description: Option<String>,
    /// The `id` of the parent package.
    pub parent: Option<String>,
}

fn folder(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(d, _)| d)
}

fn is_below(dir: &str, package: &str) -> bool {
    package.is_empty() || dir == package || dir.starts_with(&format!("{package}/"))
}

/// The folder logic of `.abapgit.xml` in the root: `true` for `FULL`.
pub(crate) fn full_folder_logic(root: &std::path::Path) -> bool {
    std::fs::read_to_string(root.join(".abapgit.xml"))
        .ok()
        .and_then(|t| {
            let start = t.find("<FOLDER_LOGIC>")? + "<FOLDER_LOGIC>".len();
            let end = t[start..].find('<')?;
            Some(t[start..start + end].trim().eq_ignore_ascii_case("FULL"))
        })
        .unwrap_or(false)
}

pub(crate) fn packages(
    files: &[FileFacts],
    full: bool,
    root_package: Option<&str>,
) -> Vec<Package> {
    let mut found: Vec<(String, Option<String>)> = files
        .iter()
        .filter(|f| {
            f.rel
                .rsplit('/')
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case("package.devc.xml"))
        })
        .map(|f| (folder(&f.rel).to_string(), f.local.description.clone()))
        .collect();
    found.sort();
    found.dedup_by(|a, b| a.0 == b.0);
    let ids: Vec<String> = found.iter().map(|(id, _)| id.clone()).collect();
    let parent_of = |id: &str| -> Option<String> {
        ids.iter()
            .filter(|p| p.as_str() != id && is_below(id, p))
            .max_by_key(|p| p.len())
            .cloned()
    };
    let topmost: Vec<&String> = ids.iter().filter(|id| parent_of(id).is_none()).collect();
    let mut out: Vec<Package> = Vec::new();
    // parents sort before their children
    for (id, description) in &found {
        let parent = parent_of(id);
        let segment = id.rsplit('/').next().unwrap_or(id).to_ascii_uppercase();
        let name = match &parent {
            None if topmost.len() == 1 => root_package.map(str::to_ascii_uppercase),
            None if full && !segment.is_empty() => Some(segment.clone()),
            None => None,
            Some(_) if full => Some(segment.clone()),
            Some(p) => out
                .iter()
                .find(|x| &x.id == p)
                .and_then(|x| x.name.clone())
                .map(|n| format!("{n}_{segment}")),
        };
        out.push(Package {
            id: id.clone(),
            name,
            description: description.clone(),
            parent,
        });
    }
    out
}

/// The package of a file: the deepest package folder above it.
pub(crate) fn package_of(packages: &[Package], rel: &str) -> Option<String> {
    let dir = folder(rel);
    packages
        .iter()
        .filter(|p| is_below(dir, &p.id))
        .max_by_key(|p| p.id.len())
        .map(|p| p.id.clone())
}
