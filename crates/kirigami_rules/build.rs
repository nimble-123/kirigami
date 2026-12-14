//! Registers every rule file under `src/rules/` (ADR-0002): one module per
//! file and its `entry` function in `ENTRIES`, sorted by file name.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rules");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("src/rules exists")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_string();
            Some((stem, p.to_str()?.to_string()))
        })
        .collect();
    names.sort();
    let mut out = String::new();
    for (stem, path) in &names {
        let _ = writeln!(out, "#[path = {path:?}]\npub mod {stem};");
    }
    out.push_str("\n/// The entry functions of all rules, sorted by rule file.\n");
    out.push_str("pub(crate) const ENTRIES: &[fn() -> crate::RuleEntry] = &[\n");
    for (stem, _) in &names {
        let _ = writeln!(out, "    {stem}::entry,");
    }
    out.push_str("];\n");
    let target = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR is set")).join("rules.rs");
    std::fs::write(target, out).expect("OUT_DIR is writable");
}
