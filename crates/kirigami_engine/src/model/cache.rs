//! The cache of per-file facts (`--cache-dir`, FR-36).
//!
//! What follows from a file alone (lines, statement counts, the statement
//! stream, procedure metrics) is stored per file under a key of the
//! kirigami version, the options, the path and the content (with the
//! macro expansion it was analysed with). Parsing and the facts that need
//! other files are always computed, so a cached run gives the same output
//! as one without the cache. An entry of another version has another key
//! and is never read; a damaged entry is computed again.

use super::facts::Local;
use crate::report::{VERSION, fnv1a};
use crate::run::Parsed;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Creates the cache folder if needed and checks that files can be written
/// there. The cache itself ignores such errors, since a run without it gives
/// the same model; a caller can warn about them.
pub fn prepare_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(format!("probe.{}.tmp", std::process::id()));
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(&probe)
}

pub(crate) struct Cache {
    dir: PathBuf,
    statements: bool,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    version: String,
    rel: String,
    len: usize,
    local: Local,
}

impl Cache {
    pub fn new(dir: PathBuf, statements: bool) -> Cache {
        // korsai-ignore[silent-error]: a run without the cache gives the same model; `prepare_dir` reports the reason
        let _ = std::fs::create_dir_all(&dir);
        Cache { dir, statements }
    }

    fn key(&self, p: &Parsed) -> String {
        let mut bytes: Vec<u8> = Vec::with_capacity(p.input.bytes.len() + 64);
        bytes.extend_from_slice(VERSION.as_bytes());
        bytes.push(0);
        bytes.push(u8::from(self.statements));
        bytes.extend_from_slice(p.input.rel.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&p.input.bytes);
        if let Some(e) = &p.expanded {
            bytes.push(0);
            bytes.extend_from_slice(e.text.text().as_bytes());
        }
        // two hashes, one of them salted, for a 128-bit key
        let a = fnv1a(&bytes);
        bytes.push(0x5a);
        let b = fnv1a(&bytes);
        format!("{a:016x}{b:016x}")
    }

    /// The facts of the file from the cache, or computed and stored.
    pub fn get_or_insert(&self, p: &Parsed, compute: impl FnOnce() -> Local) -> Local {
        let key = self.key(p);
        let path = self.dir.join(format!("{key}.json"));
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(e) = serde_json::from_str::<Entry>(&text)
            && e.version == VERSION
            && e.rel == p.input.rel
            && e.len == p.input.bytes.len()
        {
            return e.local;
        }
        let local = compute();
        let entry = Entry {
            version: VERSION.to_string(),
            rel: p.input.rel.clone(),
            len: p.input.bytes.len(),
            local,
        };
        // korsai-ignore[silent-error]: a missing entry is computed again
        if let Ok(json) = serde_json::to_string(&entry) {
            // write and rename, so that a parallel run never reads half a file
            let tmp = self.dir.join(format!("{key}.{}.tmp", std::process::id()));
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        entry.local
    }
}
