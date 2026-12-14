//! Which files a run checks (FR-01, FR-13).
//!
//! Directories are walked with the rules of `.gitignore` (also outside a
//! Git repository), hidden files are skipped, and only files with an
//! abapGit name for ABAP, CDS or metadata are kept. The global exclusion
//! patterns of the configuration remove files and whole directories. A file
//! named on the command line is checked even if its name is not abapGit's.

use crate::config::{Config, Dependency};
use crate::run::Input;
use ignore::WalkBuilder;
use kirigami_semantic::abapgit;
use std::path::{Path, PathBuf};

/// Why files could not be collected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverError {
    pub message: String,
}

impl std::fmt::Display for DiscoverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DiscoverError {}

/// The files under `paths` (files or directories), read into memory, plus
/// the files of the configured folder dependencies.
pub fn collect(config: &Config, paths: &[PathBuf]) -> Result<Vec<Input>, DiscoverError> {
    let root = std::path::absolute(&config.root).unwrap_or_else(|_| config.root.clone());
    let mut out = Vec::new();
    for path in paths {
        if !path.exists() {
            return Err(DiscoverError {
                message: format!("{}: no such file or directory", path.display()),
            });
        }
        if path.is_file() {
            out.push(read(path, &root, false)?);
            continue;
        }
        walk(path, &root, false, Some(config), &mut out)?;
    }
    for dep in &config.dependencies {
        if let Dependency::Path { path, .. } = dep {
            let dir = if path.is_absolute() {
                path.clone()
            } else {
                root.join(path)
            };
            if !dir.is_dir() {
                return Err(DiscoverError {
                    message: format!("dependency folder {} does not exist", dir.display()),
                });
            }
            walk(&dir, &root, true, None, &mut out)?;
        }
    }
    Ok(out)
}

fn walk(
    dir: &Path,
    root: &Path,
    dependency: bool,
    config: Option<&Config>,
    out: &mut Vec<Input>,
) -> Result<(), DiscoverError> {
    let root_owned = root.to_path_buf();
    let matcher = config.map(Config::exclusion);
    let excluded = move |path: &Path, is_dir: bool| {
        matcher.as_ref().is_some_and(|m| {
            let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            m.excludes(&rel_of(&abs, &root_owned), is_dir)
        })
    };
    let walker = WalkBuilder::new(dir)
        .require_git(false)
        .sort_by_file_path(Path::cmp)
        .filter_entry(move |e| !excluded(e.path(), e.file_type().is_some_and(|t| t.is_dir())))
        .build();
    for entry in walker {
        let entry = entry.map_err(|e| DiscoverError {
            message: e.to_string(),
        })?;
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if abapgit::classify(name).is_none() {
            continue;
        }
        out.push(read(path, root, dependency)?);
    }
    Ok(())
}

fn read(path: &Path, root: &Path, dependency: bool) -> Result<Input, DiscoverError> {
    let bytes = std::fs::read(path).map_err(|e| DiscoverError {
        message: format!("cannot read {}: {e}", path.display()),
    })?;
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    Ok(Input {
        path: display(path),
        rel: rel_of(&abs, root),
        bytes,
        dependency,
    })
}

/// A path as it is reported: with `/`, without a leading `./`.
pub fn display(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut s = s.as_str();
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s.to_string()
}

/// `abs` relative to `root`, with `/`; `abs` itself if it is outside.
fn rel_of(abs: &Path, root: &Path) -> String {
    match abs.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => abs.to_string_lossy().replace('\\', "/"),
    }
}

/// An input for a file that is not read from disk, such as an editor
/// buffer: reported under `path`, relative to the root of the configuration
/// for exclusion patterns.
pub fn input_for(config: &Config, path: &Path, bytes: Vec<u8>) -> Input {
    let root = std::path::absolute(&config.root).unwrap_or_else(|_| config.root.clone());
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    Input {
        path: display(path),
        rel: rel_of(&abs, &root),
        bytes,
        dependency: false,
    }
}

/// Whether the global exclusion patterns of the configuration exclude a
/// file or one of its folders below the root.
pub fn excluded(config: &Config, path: &Path) -> bool {
    let root = std::path::absolute(&config.root).unwrap_or_else(|_| config.root.clone());
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let Ok(rel) = abs.strip_prefix(&root) else {
        return false;
    };
    let mut dir = PathBuf::new();
    let parts: Vec<_> = rel.components().collect();
    for (i, part) in parts.iter().enumerate() {
        dir.push(part);
        let s = dir.to_string_lossy().replace('\\', "/");
        if config.excludes(&s, i + 1 < parts.len()) {
            return true;
        }
    }
    false
}
