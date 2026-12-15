//! The public test corpus (`corpus/manifest.toml`).
//!
//! `fetch` clones each repository at its pinned commit into
//! `corpus/repos/<name>/`. `lex` lexes every ABAP and CDS file and fails if a
//! file is not covered losslessly by its tokens or produces a lexer error; it
//! prints file, line and time totals, separately for modern and classic code.
//! `parse` parses every file, fails if a tree does not give back its source
//! or if there is a syntax error, and prints the same totals. `lint` runs
//! each repository through the engine with profile `all`, fails on an
//! `internal_error` and prints findings and time per rule.

use crate::root;
use abap_syntax::cds::Dialect;
use abap_syntax::{Lexed, SourceText, TokenKind, abap, cds};
use kirigami_engine::{Config, INTERNAL_ERROR, Input, Report, check};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub(crate) repo: Vec<Repo>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Repo {
    pub(crate) name: String,
    url: String,
    commit: String,
    #[allow(dead_code, reason = "documents the license; checked by review")]
    spdx: String,
    pub(crate) include: Vec<String>,
    #[serde(default)]
    pub(crate) exclude: Vec<String>,
    modern: bool,
}

pub(crate) fn manifest() -> Result<Manifest, String> {
    let path = root().join("corpus/manifest.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .map_err(|e| format!("git: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {} failed in {}",
            args.join(" "),
            dir.display()
        ))
    }
}

pub fn fetch() -> Result<(), String> {
    for r in manifest()?.repo {
        let dir = root().join("corpus/repos").join(&r.name);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if !dir.join(".git").exists() {
            git(&dir, &["init", "-q"])?;
            git(&dir, &["remote", "add", "origin", &r.url])?;
        }
        git(&dir, &["fetch", "-q", "--depth", "1", "origin", &r.commit])?;
        git(&dir, &["checkout", "-q", "--force", &r.commit])?;
        eprintln!("fetched {} @ {}", r.name, &r.commit[..12]);
    }
    Ok(())
}

/// The language of an abapGit file, from its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Abap,
    FlowLogic,
    Cds(Dialect),
}

fn lang_of(name: &str) -> Option<Lang> {
    let name = name.to_ascii_lowercase();
    let ext = |e: &str| name.ends_with(e);
    Some(if ext(".abap") && name.contains(".screen_") {
        Lang::FlowLogic
    } else if ext(".abap") {
        Lang::Abap
    } else if ext(".asddls") {
        Lang::Cds(Dialect::Ddls)
    } else if ext(".asddlxs") {
        Lang::Cds(Dialect::Ddlx)
    } else if ext(".asdcls") {
        Lang::Cds(Dialect::Dcl)
    } else if ext(".asbdef") {
        Lang::Cds(Dialect::Bdef)
    } else if ext(".srvdsrv") {
        Lang::Cds(Dialect::Srvd)
    } else {
        return None;
    })
}

/// Minimal glob match: `**` matches any path, `*` any part of one name.
pub(crate) fn glob(pattern: &str, path: &str) -> bool {
    fn m(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) if p.get(1) == Some(&b'*') => {
                let rest = if p.get(2) == Some(&b'/') {
                    &p[3..]
                } else {
                    &p[2..]
                };
                (0..=s.len()).any(|k| m(rest, &s[k..]))
            }
            (Some(b'*'), _) => (0..=s.len())
                .take_while(|&k| k == 0 || s[k - 1] != b'/')
                .any(|k| m(&p[1..], &s[k..])),
            (Some(a), Some(b)) if a == b => m(&p[1..], &s[1..]),
            _ => false,
        }
    }
    m(pattern.as_bytes(), path.as_bytes())
}

/// Lintable files of one repository: relative path, absolute path, language;
/// sorted by path.
fn files(r: &Repo) -> Vec<(String, PathBuf, Lang)> {
    let base = root().join("corpus/repos").join(&r.name);
    let mut out = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(rel) = path.strip_prefix(&base) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let Some(lang) = path.file_name().and_then(|n| lang_of(&n.to_string_lossy())) else {
                continue;
            };
            if r.include.iter().any(|g| glob(g, &rel)) && !r.exclude.iter().any(|g| glob(g, &rel)) {
                out.push((rel, path, lang));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[derive(Default)]
struct Totals {
    files: usize,
    lines: usize,
    bytes: usize,
    time: Duration,
}

impl Totals {
    fn add(&mut self, lines: usize, bytes: usize, time: Duration) {
        self.files += 1;
        self.lines += lines;
        self.bytes += bytes;
        self.time += time;
    }

    fn print(&self, label: &str) {
        let secs = self.time.as_secs_f64();
        let rate = if secs > 0.0 {
            self.bytes as f64 / secs / 1e6
        } else {
            0.0
        };
        println!(
            "{label:<8} {:>6} files {:>9} lines {:>9.1} ms {:>8.0} MB/s",
            self.files,
            self.lines,
            secs * 1e3,
            rate
        );
    }
}

/// Problems of one lexed file: gaps or overlaps between tokens and lexer
/// errors.
fn problems<K: TokenKind>(text: &str, lexed: &Lexed<K>) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0u32;
    for t in &lexed.tokens {
        if t.span.start != at || t.span.is_empty() {
            out.push(format!("token {t:?} does not continue at byte {at}"));
            return out;
        }
        at = t.span.end;
    }
    if at as usize != text.len() {
        out.push(format!("tokens end at byte {at} of {}", text.len()));
    }
    let index = abap_syntax::LineIndex::new(text);
    for e in &lexed.errors {
        let p = index.position(e.span.start);
        out.push(format!("{}:{}: {e}", p.line, p.column));
    }
    out
}

pub fn lex() -> Result<(), String> {
    let mut modern = Totals::default();
    let mut classic = Totals::default();
    let mut failures = Vec::new();
    for r in manifest()?.repo {
        let list = files(&r);
        if list.is_empty() {
            return Err(format!(
                "no files for {}; run `cargo xtask corpus fetch`",
                r.name
            ));
        }
        for (rel, path, lang) in list {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let src = match SourceText::decode(&bytes) {
                Ok(src) => src,
                Err(e) => {
                    failures.push(format!("{}/{rel}: {e}", r.name));
                    continue;
                }
            };
            let text = src.text();
            let start = Instant::now();
            let found = match lang {
                Lang::Abap | Lang::FlowLogic => problems(text, &abap::lex(&src)),
                Lang::Cds(d) => problems(text, &cds::lex(&src, d)),
            };
            let time = start.elapsed();
            failures.extend(found.into_iter().map(|p| format!("{}/{rel}:{p}", r.name)));
            let totals = if r.modern { &mut modern } else { &mut classic };
            totals.add(text.lines().count(), text.len(), time);
        }
    }
    modern.print("modern");
    classic.print("classic");
    if failures.is_empty() {
        Ok(())
    } else {
        for f in &failures {
            eprintln!("{f}");
        }
        Err(format!("{} problems in the corpus", failures.len()))
    }
}

/// Parses one file; returns the syntax errors as `line:column: message`, and
/// a problem if the tree does not reproduce the source.
fn parse_file(src: &SourceText, lang: Lang) -> (Vec<(u32, u32, String)>, Option<String>) {
    let text = src.text();
    let (tree_text, errors) = match lang {
        Lang::Abap | Lang::FlowLogic => {
            let mode = if lang == Lang::FlowLogic {
                kirigami_parser::abap::Mode::FlowLogic
            } else {
                kirigami_parser::abap::Mode::Program
            };
            let p = kirigami_parser::abap::parse_with(src, mode);
            (p.syntax().to_string(), p.errors().to_vec())
        }
        Lang::Cds(d) => {
            let p = kirigami_parser::cds::parse(src, d);
            (p.syntax().to_string(), p.errors().to_vec())
        }
    };
    let index = abap_syntax::LineIndex::new(text);
    let errors = errors
        .into_iter()
        .map(|e| {
            let p = index.position(e.span.start);
            (p.line, p.column, e.message)
        })
        .collect();
    let lossless = (tree_text != text).then(|| "tree does not reproduce the source".to_string());
    (errors, lossless)
}

pub fn parse(list: bool) -> Result<(), String> {
    let mut modern = Totals::default();
    let mut classic = Totals::default();
    let mut failures = Vec::new();
    let mut errors: Vec<(String, String)> = Vec::new();
    for r in manifest()?.repo {
        let list_files = files(&r);
        if list_files.is_empty() {
            return Err(format!(
                "no files for {}; run `cargo xtask corpus fetch`",
                r.name
            ));
        }
        for (rel, path, lang) in list_files {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let src = match SourceText::decode(&bytes) {
                Ok(src) => src,
                Err(e) => {
                    failures.push(format!("{}/{rel}: {e}", r.name));
                    continue;
                }
            };
            let start = Instant::now();
            let (errs, lossless) = parse_file(&src, lang);
            let time = start.elapsed();
            if let Some(p) = lossless {
                failures.push(format!("{}/{rel}: {p}", r.name));
            }
            for (line, col, msg) in errs {
                errors.push((msg, format!("{}/{rel}:{line}:{col}", r.name)));
            }
            let totals = if r.modern { &mut modern } else { &mut classic };
            totals.add(src.text().lines().count(), src.text().len(), time);
        }
    }
    modern.print("modern");
    classic.print("classic");
    if list {
        for (msg, at) in &errors {
            println!("{at}: {msg}");
        }
    } else if !errors.is_empty() {
        let mut groups: std::collections::BTreeMap<&str, (usize, &str)> = Default::default();
        for (msg, at) in &errors {
            let e = groups.entry(msg.as_str()).or_insert((0, at.as_str()));
            e.0 += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
        println!("syntax errors by message (count, first location):");
        for (msg, (n, at)) in groups.iter().take(60) {
            println!("{n:>6}  {msg}  ({at})");
        }
    }
    for f in &failures {
        eprintln!("{f}");
    }
    if failures.is_empty() && errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} syntax errors, {} other problems in the corpus",
            errors.len(),
            failures.len()
        ))
    }
}

/// Every file of a repository the engine reads: sources and abapGit
/// metadata, as engine inputs relative to the repository.
pub(crate) fn inputs(r: &Repo) -> Result<Vec<Input>, String> {
    inputs_in(
        &root().join("corpus/repos").join(&r.name),
        &r.include,
        &r.exclude,
    )
}

/// Every file under `base` the engine reads whose relative path matches
/// `include` and not `exclude`.
pub(crate) fn inputs_in(
    base: &Path,
    include: &[String],
    exclude: &[String],
) -> Result<Vec<Input>, String> {
    let base = base.to_path_buf();
    let mut out = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(rel) = path.strip_prefix(&base) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let name = rel.to_ascii_lowercase();
            let known = name.ends_with(".xml") || lang_of(&name).is_some();
            if known
                && include.iter().any(|g| glob(g, &rel))
                && !exclude.iter().any(|g| glob(g, &rel))
            {
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                out.push(Input::new(rel, bytes));
            }
        }
    }
    Ok(out)
}

/// A configuration with profile `all`, reduced to the rules `keep` accepts.
fn config_all(keep: impl Fn(&str) -> bool) -> Result<Config, String> {
    let mut config = Config::from_toml("extends = \"all\"\n", root()).map_err(|e| e.to_string())?;
    config.rules.retain(|r| keep(r.entry.meta.id));
    Ok(config)
}

/// Runs every repository through the engine with the given configuration;
/// returns the reports and the best time of three runs, against noise.
fn lint_all(repos: &[(String, Vec<Input>)], config: &Config) -> (Vec<Report>, Duration) {
    let mut best = Duration::MAX;
    let mut reports = Vec::new();
    for _ in 0..3 {
        let inputs: Vec<_> = repos.iter().map(|(_, i)| i.clone()).collect();
        let start = Instant::now();
        reports = inputs.into_iter().map(|i| check(config, i)).collect();
        best = best.min(start.elapsed());
    }
    (reports, best)
}

pub fn lint() -> Result<(), String> {
    let mut repos = Vec::new();
    let mut lines = 0;
    for r in manifest()?.repo {
        let inputs = inputs(&r)?;
        if inputs.is_empty() {
            return Err(format!(
                "no files for {}; run `cargo xtask corpus fetch`",
                r.name
            ));
        }
        lines += inputs
            .iter()
            .filter(|i| !i.rel.ends_with(".xml"))
            .map(|i| i.bytes.iter().filter(|&&b| b == b'\n').count())
            .sum::<usize>();
        repos.push((r.name, inputs));
    }
    let files: usize = repos.iter().map(|(_, i)| i.len()).sum();

    // parsing and the registry alone, to tell rule time from engine time
    let (_, base) = lint_all(&repos, &config_all(|_| false)?);
    let all = config_all(|_| true)?;
    let (reports, total) = lint_all(&repos, &all);
    println!(
        "profile all: {files} files, {lines} lines, {} rules in {:.0} ms ({:.0} ms without rules), {:.0} lines/s",
        all.rules.len(),
        total.as_secs_f64() * 1e3,
        base.as_secs_f64() * 1e3,
        lines as f64 / total.as_secs_f64()
    );

    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut internal = Vec::new();
    for ((name, _), report) in repos.iter().zip(&reports) {
        for d in &report.diagnostics {
            *counts.entry(d.rule).or_default() += 1;
            if d.rule == INTERNAL_ERROR {
                let file = &report.files[d.file].path;
                internal.push(format!("{name}/{file}: {}", d.message));
            }
        }
    }
    println!("{:<28} {:>9} {:>10}", "rule", "findings", "time (ms)");
    for rule in &all.rules {
        let id = rule.entry.meta.id;
        let (_, alone) = lint_all(&repos, &config_all(|r| r == id)?);
        let own = alone.saturating_sub(base);
        println!(
            "{id:<28} {:>9} {:>10.1}",
            counts.get(id).copied().unwrap_or(0),
            own.as_secs_f64() * 1e3
        );
    }
    editor_latency(&repos, &all);
    for i in &internal {
        eprintln!("{i}");
    }
    if internal.is_empty() {
        Ok(())
    } else {
        Err(format!("{} internal errors in the corpus", internal.len()))
    }
}

/// `corpus fix`: applies the safe fixes of profile `all` to each repository
/// in memory and checks that a second `fix` changes nothing (QS-7).
/// The limits of keyword_case and unnecessary_chaining are lifted: they would leave findings for a
/// second run.
pub fn fix() -> Result<(), String> {
    // both rules stop after a number of findings per file, so a file
    // with more would need more runs; without the limit one run fixes all.
    let config = Config::from_toml(
        "extends = \"all\"\n[rules.keyword_case]\nmax_issues_per_file = 1000000\n[rules.unnecessary_chaining]\nmax_issues_per_file = 1000000\n",
        root(),
    )
    .map_err(|e| e.to_string())?;
    let mut problems = Vec::new();
    let (mut files, mut applied) = (0, 0);
    let start = Instant::now();
    for r in manifest()?.repo {
        let mut inputs = inputs(&r)?;
        if inputs.is_empty() {
            return Err(format!(
                "no files for {}; run `cargo xtask corpus fetch`",
                r.name
            ));
        }
        let first = kirigami_engine::fix(&config, inputs.clone());
        files += first.files.len();
        applied += first.applied();
        for f in &first.files {
            if let Some(input) = inputs.iter_mut().find(|i| i.path == f.path) {
                input.bytes = f.fixed.clone();
            }
        }
        let second = kirigami_engine::fix(&config, inputs);
        for f in &second.files {
            problems.push(format!(
                "{}/{}: a second fix applied {} more",
                r.name, f.path, f.applied
            ));
        }
    }
    println!(
        "profile all: {applied} fixes in {files} files in {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    for p in &problems {
        eprintln!("{p}");
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{} files are not idempotent", problems.len()))
    }
}

/// The editor case (NFR-01, QS-2): in the largest repository, the 20
/// largest files are changed one by one; each change parses the file again
/// and checks it against the registry of all files, as the language server
/// does before it checks the other files of the object.
fn editor_latency(repos: &[(String, Vec<Input>)], config: &Config) {
    editor_case(repos, config);
}

/// Median and maximum of the editor case, printed on the way.
pub(crate) fn editor_case(
    repos: &[(String, Vec<Input>)],
    config: &Config,
) -> Option<(Duration, Duration)> {
    let (name, inputs) = repos.iter().max_by_key(|(_, i)| i.len())?;
    let mut workspace = kirigami_engine::Workspace::new(inputs.clone());
    let mut largest: Vec<&Input> = inputs.iter().filter(|i| !i.rel.ends_with(".xml")).collect();
    largest.sort_by_key(|i| std::cmp::Reverse(i.bytes.len()));
    let mut times: Vec<Duration> = largest
        .iter()
        .take(20)
        .map(|input| {
            let start = Instant::now();
            workspace.update((*input).clone());
            let _ = workspace.check(config, Some(std::slice::from_ref(&input.path)));
            start.elapsed()
        })
        .collect();
    times.sort();
    let (median, max) = (*times.get(times.len() / 2)?, *times.last()?);
    println!(
        "editor ({name}, {} files, 20 largest changed, largest {} KiB): median {:.1} ms, max {:.1} ms",
        inputs.len(),
        largest.first().map_or(0, |i| i.bytes.len() / 1024),
        median.as_secs_f64() * 1e3,
        max.as_secs_f64() * 1e3
    );
    Some((median, max))
}
