//! Dependencies from Git repositories (FR-06).
//!
//! A Git dependency is fetched with the `git` command into a cache folder
//! and then read like a folder dependency. The folder of a dependency is
//! `<cache>/<name>-<hash of URL and revision>`. A revision that is a full
//! commit hash never changes, so its checkout is reused as it is; any other
//! revision (a branch, a tag, or none for the default branch) is fetched
//! again when its checkout is older than [`REFRESH`]. Without network the
//! cached checkout is used; without cache the dependency is skipped with a
//! warning, and the run goes on, tolerant as without dependencies.

use crate::config::{Config, Dependency};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

/// How long a checkout of a branch or tag is used before it is fetched again.
pub const REFRESH: Duration = Duration::from_secs(24 * 60 * 60);

/// The file in a checkout that records when it was fetched.
const STAMP: &str = ".kirigami-fetched";

/// The cache folder: `KIRIGAMI_CACHE_DIR`, else the platform's cache folder
/// (`$XDG_CACHE_HOME`, `~/.cache`, `~/Library/Caches`, `%LOCALAPPDATA%`)
/// with `kirigami/deps`.
pub fn default_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("KIRIGAMI_CACHE_DIR") {
        return PathBuf::from(dir);
    }
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Caches"))
    } else {
        env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache")))
    };
    base.unwrap_or_else(std::env::temp_dir)
        .join("kirigami")
        .join("deps")
}

/// FNV-1a, stable across Rust versions, for folder names.
fn hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn is_commit(rev: &str) -> bool {
    rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit())
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn fresh(dir: &Path) -> bool {
    std::fs::metadata(dir.join(".git").join(STAMP))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < REFRESH)
}

/// Fetches one revision into `dir`, replacing what was there.
fn fetch(url: &str, rev: Option<&str>, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    if !dir.join(".git").is_dir() {
        git(dir, &["init", "--quiet"])?;
    }
    git(
        dir,
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            url,
            rev.unwrap_or("HEAD"),
        ],
    )?;
    git(dir, &["checkout", "--quiet", "--force", "FETCH_HEAD"])?;
    git(dir, &["clean", "--quiet", "-fdx"])?;
    std::fs::write(dir.join(".git").join(STAMP), url)
        .map_err(|e| format!("cannot write {}: {e}", dir.display()))
}

/// The checkout of a Git dependency, fetched if needed. `Err` carries a
/// warning when there is no usable checkout.
pub fn checkout(
    name: &str,
    url: &str,
    rev: Option<&str>,
    cache: &Path,
    warnings: &mut Vec<String>,
) -> Result<PathBuf, String> {
    let key = format!("{url}#{}", rev.unwrap_or(""));
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dir = cache.join(format!("{safe}-{:016x}", hash(&key)));
    let cached = dir.join(".git").join(STAMP).is_file();
    if cached && (rev.is_some_and(is_commit) || fresh(&dir)) {
        return Ok(dir);
    }
    match fetch(url, rev, &dir) {
        Ok(()) => Ok(dir),
        Err(e) if cached => {
            warnings.push(format!(
                "dependency `{name}`: cannot update {url} ({e}); the cached checkout is used"
            ));
            Ok(dir)
        }
        Err(e) => Err(format!(
            "dependency `{name}`: cannot fetch {url} ({e}); the dependency is ignored"
        )),
    }
}

/// Replaces the Git dependencies of a configuration with folders of their
/// checkouts in `cache`. Returns warnings; a dependency without checkout is
/// removed.
pub fn resolve(config: &mut Config, cache: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    let cache = std::path::absolute(cache).unwrap_or_else(|_| cache.to_path_buf());
    let cache = cache.as_path();
    let deps = std::mem::take(&mut config.dependencies);
    for dep in deps {
        match dep {
            Dependency::Git { name, url, rev } => {
                match checkout(&name, &url, rev.as_deref(), cache, &mut warnings) {
                    Ok(path) => config.dependencies.push(Dependency::Path { name, path }),
                    Err(w) => warnings.push(w),
                }
            }
            other => config.dependencies.push(other),
        }
    }
    warnings
}
