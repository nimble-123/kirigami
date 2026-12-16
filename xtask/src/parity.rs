//! `cargo xtask parity`: the parity test against abaplint (PRD G1, NFR-05).
//!
//! The pinned abaplint (`tools/parity`) and kirigami check every repository
//! of the corpus with the same `abaplint.json` (`corpus/parity/`): abaplint
//! reads it directly, kirigami through `kirigami import`, which is tested
//! along the way. Findings are compared by rule, file and line. A finding
//! that only one tool reports must match an entry of
//! `corpus/parity-exceptions.toml`; an entry that matches nothing is an
//! error too, so the list stays current.

use crate::corpus::{Repo, glob, inputs_in, manifest};
use crate::root;
use kirigami_engine::{Config, check, import};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The configuration both tools run with.
const CONFIG: &str = "corpus/parity/abaplint.json";
const EXCEPTIONS: &str = "corpus/parity-exceptions.toml";
/// The language version of the run; the profile's own is older than
/// S/4HANA.
const VERSION: &str = "v816";
/// Where the configuration is written for abaplint, in each repository.
pub(crate) const CONFIG_IN_REPO: &str = "abaplint.parity.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Abaplint,
    Kirigami,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exceptions {
    exception: Vec<Exception>,
}

/// A known, explained difference.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exception {
    id: String,
    /// The tool that reports the finding alone.
    side: Side,
    rule: Option<String>,
    /// A part of the message of that tool.
    message: Option<String>,
    repo: Option<String>,
    /// A glob on the path in the repository.
    path: Option<String>,
    line: Option<u32>,
    /// The line calls a macro defined in the same file.
    #[serde(default)]
    macro_call: bool,
    /// The method, form or function module that begins at the line calls
    /// a macro defined in the same file.
    #[serde(default)]
    block_calls_macro: bool,
    /// abaplint reports a parser error in the file.
    #[serde(default)]
    abaplint_parser_error: bool,
    /// abaplint's syntax check (`check_syntax`) reports an error in the
    /// object of the file: rules that need the syntax check skip it.
    #[serde(default)]
    abaplint_syntax_error: bool,
    /// The message names an object of the repository with an error of
    /// abaplint's syntax check: abaplint treats its types as unknown.
    #[serde(default)]
    abaplint_syntax_error_named: bool,
    /// The run (`clean` or `all`) the entry is for; both without it.
    profile: Option<String>,
    #[allow(dead_code, reason = "documents the entry; read by people")]
    reason: String,
    #[allow(dead_code, reason = "documents the entry; read by people")]
    issue: Option<u32>,
}

/// A finding reduced to what both tools have in common.
#[derive(Debug, Clone)]
pub(crate) struct Finding {
    rule: String,
    path: String,
    line: u32,
    message: String,
}

type Key = (String, String, u32);

fn key(f: &Finding) -> Key {
    (f.rule.clone(), f.path.clone(), f.line)
}

/// One repository to compare: its directory and the files to check.
pub(crate) struct Target {
    pub(crate) name: String,
    pub(crate) dir: PathBuf,
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
}

pub(crate) fn targets(path: Option<&str>) -> Result<Vec<Target>, String> {
    if let Some(p) = path {
        let dir = std::path::absolute(p).map_err(|e| format!("{p}: {e}"))?;
        return Ok(vec![Target {
            name: dir
                .file_name()
                .map_or("project".into(), |n| n.to_string_lossy().into_owned()),
            dir,
            include: vec!["src/**".into()],
            exclude: Vec::new(),
        }]);
    }
    Ok(manifest()?
        .repo
        .into_iter()
        .map(|r: Repo| Target {
            dir: root().join("corpus/repos").join(&r.name),
            name: r.name,
            include: r.include,
            exclude: r.exclude,
        })
        .collect())
}

/// The binary of the pinned abaplint, installed with `npm ci` if needed.
pub(crate) fn abaplint() -> Result<PathBuf, String> {
    let tools = root().join("tools/parity");
    let bin = tools.join(if cfg!(windows) {
        "node_modules/.bin/abaplint.cmd"
    } else {
        "node_modules/.bin/abaplint"
    });
    if !bin.exists() {
        let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
        let status = Command::new(npm)
            .args(["ci", "--no-audit", "--no-fund"])
            .current_dir(&tools)
            .status()
            .map_err(|e| format!("npm: {e}; abaplint needs Node.js"))?;
        if !status.success() {
            return Err("npm ci in tools/parity failed".into());
        }
    }
    Ok(bin)
}

/// The configuration for abaplint: the profile with the language version
/// of the run and only the rules kirigami has.
pub(crate) fn abaplint_config() -> Result<Value, String> {
    let path = root().join(CONFIG);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut json: Value = serde_json::from_str(&import::strip_json_comments(&text))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    json["syntax"]["version"] = Value::from(VERSION);
    if let Some(rules) = json.get_mut("rules").and_then(Value::as_object_mut) {
        rules.retain(|id, _| kirigami_rules::find(id).is_some());
    }
    Ok(json)
}

/// The configuration of the second run: every rule kirigami has, with
/// abaplint's default options (`"rule": true`).
pub(crate) fn abaplint_config_all() -> Result<Value, String> {
    let mut json = abaplint_config()?;
    let rules: serde_json::Map<String, Value> = kirigami_rules::all()
        .iter()
        .map(|r| (r.meta.id.to_string(), Value::Bool(true)))
        .collect();
    json["rules"] = Value::Object(rules);
    Ok(json)
}

/// abaplint's syntax check, run along for `abaplint_syntax_error`.
const SYNTAX_CHECK: &str = "check_syntax";

fn with_syntax_check(config: &Value) -> Value {
    let mut c = config.clone();
    if let Some(rules) = c.get_mut("rules").and_then(Value::as_object_mut) {
        rules.entry(SYNTAX_CHECK).or_insert(Value::Bool(true));
    }
    c
}

/// Spreads syntax errors over programs and their includes: abaplint checks
/// an include as part of its main program.
fn with_program_includes(
    dir: &Path,
    mut errors: HashSet<(String, String)>,
) -> HashSet<(String, String)> {
    // includes by program, from `INCLUDE name.` lines of the sources
    let mut edges: Vec<(String, String)> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let Some(program) = name.strip_suffix(".prog.abap") else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(&p) else {
                continue;
            };
            for line in text.lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                if let [kw, inc, ..] = words.as_slice()
                    && kw.eq_ignore_ascii_case("INCLUDE")
                    && !matches!(inc.to_ascii_uppercase().as_str(), "TYPE" | "STRUCTURE")
                {
                    let inc = inc.trim_end_matches('.').to_ascii_uppercase();
                    edges.push((program.replace('#', "/").to_ascii_uppercase(), inc));
                }
            }
        }
    }
    loop {
        let before = errors.len();
        for (program, include) in &edges {
            let p = ("PROG".to_string(), program.clone());
            let i = ("PROG".to_string(), include.clone());
            if errors.contains(&p) || errors.contains(&i) {
                errors.insert(p);
                errors.insert(i);
            }
        }
        if errors.len() == before {
            return errors;
        }
    }
}

/// The abapGit object (type and name) of a path.
fn object_key(path: &str) -> Option<(String, String)> {
    kirigami_semantic::abapgit::classify(path).map(|n| (n.object_type, n.object_name))
}

/// The path of a finding relative to the repository, with `/`.
fn relative(dir: &Path, file: &str) -> String {
    let file = file.replace('\\', "/");
    let dir = dir.to_string_lossy().replace('\\', "/");
    file.strip_prefix(&dir)
        .unwrap_or(&file)
        .trim_start_matches(['/', '.'])
        .to_string()
}

pub(crate) fn run_abaplint(
    bin: &Path,
    t: &Target,
    config: &Value,
) -> Result<(Vec<Finding>, Duration), String> {
    let file = t.dir.join(CONFIG_IN_REPO);
    std::fs::write(&file, config.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    let start = Instant::now();
    let out = Command::new(bin)
        .args([CONFIG_IN_REPO, "--format", "json"])
        .current_dir(&t.dir)
        .output()
        .map_err(|e| format!("abaplint: {e}"))?;
    let elapsed = start.elapsed();
    let _ = std::fs::remove_file(&file);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let last = stdout
        .lines()
        .rev()
        .find(|l| l.starts_with('['))
        .ok_or_else(|| {
            format!(
                "abaplint gave no JSON for {}: {}",
                t.name,
                String::from_utf8_lossy(&out.stderr)
            )
        })?;
    let issues: Vec<Value> =
        serde_json::from_str(last).map_err(|e| format!("abaplint JSON for {}: {e}", t.name))?;
    let findings = issues
        .iter()
        .map(|i| Finding {
            rule: i["key"].as_str().unwrap_or("").to_string(),
            path: relative(&t.dir, i["file"].as_str().unwrap_or("")),
            line: i["start"]["row"].as_u64().unwrap_or(0) as u32,
            message: i["description"].as_str().unwrap_or("").to_string(),
        })
        .collect();
    Ok((findings, elapsed))
}

fn run_kirigami(t: &Target, toml: &str) -> Result<(Vec<Finding>, Duration), String> {
    let config = Config::from_toml(toml, &t.dir).map_err(|e| format!("imported config: {e}"))?;
    let inputs = inputs_in(&t.dir, &t.include, &t.exclude)?;
    let start = Instant::now();
    let report = check(&config, inputs);
    let elapsed = start.elapsed();
    let findings = report
        .diagnostics
        .iter()
        .map(|d| Finding {
            rule: d.rule.to_string(),
            path: report.files[d.file].rel.clone(),
            line: d.start.line,
            message: d.message.clone(),
        })
        .collect();
    Ok((findings, elapsed))
}

/// Lines and macro names of the files of a repository, read on demand.
#[derive(Default)]
struct Sources {
    files: HashMap<String, (Vec<String>, Vec<String>)>,
}

impl Sources {
    fn get(&mut self, dir: &Path, path: &str) -> &(Vec<String>, Vec<String>) {
        self.files.entry(path.to_string()).or_insert_with(|| {
            let text = std::fs::read(dir.join(path))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            let macros = lines
                .iter()
                .filter_map(|l| {
                    let mut words = l.split_whitespace();
                    words
                        .next()
                        .filter(|w| w.eq_ignore_ascii_case("DEFINE"))
                        .and_then(|_| words.next())
                        .map(|n| n.trim_end_matches('.').to_ascii_lowercase())
                })
                .collect();
            (lines, macros)
        })
    }

    fn calls_macro(&mut self, dir: &Path, path: &str, line: u32) -> bool {
        let (lines, macros) = self.get(dir, path);
        lines
            .get(line.saturating_sub(1) as usize)
            .is_some_and(|l| macros.contains(&first_word(l)))
    }

    fn block_calls_macro(&mut self, dir: &Path, path: &str, line: u32) -> bool {
        let (lines, macros) = self.get(dir, path);
        lines
            .iter()
            .skip(line as usize)
            .map(|l| first_word(l))
            .take_while(|w| !matches!(w.as_str(), "endmethod" | "endform" | "endfunction"))
            .any(|w| macros.contains(&w))
    }
}

/// The first word of a line in lower case, without `.`, `:` and `,`.
fn first_word(line: &str) -> String {
    line.trim_start()
        .chars()
        .take_while(|c| !c.is_whitespace() && !matches!(c, '.' | ':' | ','))
        .collect::<String>()
        .to_ascii_lowercase()
}

struct Difference<'f> {
    side: Side,
    finding: &'f Finding,
}

/// Rules whose abaplint findings repeat: abaplint checks each object with
/// the scopes it uses, so `unknown_types` reports a parameter of an
/// interface again for every class that implements it, each time at the
/// interface. kirigami reports it once; the repeats are left out.
const REPEATING_RULES: &[&str] = &["unknown_types"];

fn without_repeats(findings: Vec<Finding>) -> Vec<Finding> {
    let mut seen = HashSet::new();
    findings
        .into_iter()
        .filter(|f| {
            !REPEATING_RULES.contains(&f.rule.as_str())
                || seen.insert((
                    f.rule.clone(),
                    f.path.clone(),
                    f.line,
                    unqualified(&f.message),
                ))
        })
        .collect()
}

/// The message without the interface of a type name: abaplint reports a
/// type of an interface as `"ZIF~TY"` for the implementing class and as
/// `"TY"` for the interface itself.
fn unqualified(message: &str) -> String {
    match (message.find('"'), message.find('~')) {
        (Some(q), Some(t)) if q < t && !message[q + 1..t].contains('"') => {
            format!("{}{}", &message[..=q], &message[t + 1..])
        }
        _ => message.to_string(),
    }
}

/// The findings only one tool reports, and per rule the number both report.
fn differences<'f>(
    a: &'f [Finding],
    k: &'f [Finding],
) -> (Vec<Difference<'f>>, HashMap<&'f str, usize>) {
    let mut left: HashMap<Key, Vec<&Finding>> = HashMap::new();
    for f in k {
        left.entry(key(f)).or_default().push(f);
    }
    let mut out = Vec::new();
    let mut same = HashMap::new();
    // findings whose messages begin with the same word pair up first, so
    // that of several findings on one line the one kirigami lacks stays a
    // difference
    let mut rest = Vec::new();
    for f in a {
        let bucket = left.get_mut(&key(f));
        match bucket.and_then(|b| {
            let i = b
                .iter()
                .position(|k| first_word(&k.message) == first_word(&f.message))?;
            Some(b.swap_remove(i))
        }) {
            Some(_) => *same.entry(f.rule.as_str()).or_default() += 1,
            None => rest.push(f),
        }
    }
    for f in rest {
        match left.get_mut(&key(f)).and_then(Vec::pop) {
            Some(_) => *same.entry(f.rule.as_str()).or_default() += 1,
            None => out.push(Difference {
                side: Side::Abaplint,
                finding: f,
            }),
        }
    }
    for fs in left.into_values() {
        out.extend(fs.into_iter().map(|f| Difference {
            side: Side::Kirigami,
            finding: f,
        }));
    }
    out.sort_by(|x, y| {
        (x.side, &x.finding.path, x.finding.line, &x.finding.rule).cmp(&(
            y.side,
            &y.finding.path,
            y.finding.line,
            &y.finding.rule,
        ))
    });
    (out, same)
}

/// What abaplint finds wrong in a repository: files with parser errors,
/// objects with syntax errors.
struct AbaplintErrors<'a> {
    parser: &'a [String],
    syntax: &'a HashSet<(String, String)>,
}

fn matches(
    e: &Exception,
    profile: &str,
    repo: &str,
    d: &Difference<'_>,
    errors: &AbaplintErrors<'_>,
    sources: &mut Sources,
    dir: &Path,
) -> bool {
    let f = d.finding;
    e.side == d.side
        && e.profile.as_ref().is_none_or(|p| p == profile)
        && e.rule.as_ref().is_none_or(|r| *r == f.rule)
        && e.message
            .as_ref()
            .is_none_or(|m| f.message.contains(m.as_str()))
        && e.repo.as_ref().is_none_or(|r| r == repo)
        && e.path.as_ref().is_none_or(|p| glob(p, &f.path))
        && e.line.is_none_or(|l| l == f.line)
        && (!e.abaplint_parser_error || errors.parser.contains(&f.path))
        && (!e.abaplint_syntax_error
            || object_key(&f.path).is_some_and(|k| errors.syntax.contains(&k)))
        && (!e.abaplint_syntax_error_named || names_erroneous_object(&f.message, errors.syntax))
        && (!e.macro_call || sources.calls_macro(dir, &f.path, f.line))
        && (!e.block_calls_macro || sources.block_calls_macro(dir, &f.path, f.line))
}

/// Whether a message names an object with abaplint syntax errors.
fn names_erroneous_object(message: &str, syntax: &HashSet<(String, String)>) -> bool {
    message
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '/'))
        .filter(|w| !w.is_empty())
        .any(|w| {
            let w = w.to_ascii_uppercase();
            syntax.iter().any(|(_, name)| name.eq_ignore_ascii_case(&w))
        })
}

#[derive(Default)]
struct Counts {
    same: usize,
    explained: usize,
    open: usize,
}

/// The runs of the parity test: the profile clean with its options, and
/// every rule with abaplint's defaults.
pub(crate) const PROFILES: &[&str] = &["clean", "all"];

pub fn run(path: Option<&str>, only: Option<&str>) -> Result<(), String> {
    let bin = abaplint()?;
    let exceptions: Exceptions = {
        let p = root().join(EXCEPTIONS);
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        toml::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?
    };
    let mut used = vec![0usize; exceptions.exception.len()];
    let mut open = Vec::new();
    for &profile in PROFILES.iter().filter(|p| only.is_none_or(|o| o == **p)) {
        let config = match profile {
            "clean" => abaplint_config()?,
            _ => abaplint_config_all()?,
        };
        println!("== profile {profile}");
        run_profile(
            &bin,
            profile,
            &config,
            path,
            &exceptions,
            &mut used,
            &mut open,
        )?;
    }
    for (e, n) in exceptions.exception.iter().zip(&used) {
        println!("exception {:<40} {n:>5}", e.id);
    }
    for o in &open {
        eprintln!("{o}");
    }
    let unused: Vec<&str> = exceptions
        .exception
        .iter()
        .zip(&used)
        .filter(|(_, n)| **n == 0)
        .map(|(e, _)| e.id.as_str())
        .collect();
    if path.is_none() && only.is_none() && !unused.is_empty() {
        return Err(format!(
            "exceptions that match nothing: {}",
            unused.join(", ")
        ));
    }
    if open.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} unexplained differences to abaplint",
            open.len()
        ))
    }
}

fn run_profile(
    bin: &Path,
    profile: &str,
    config: &Value,
    path: Option<&str>,
    exceptions: &Exceptions,
    used: &mut [usize],
    open: &mut Vec<String>,
) -> Result<(), String> {
    let imported = import(&config.to_string()).map_err(|e| e.to_string())?;
    let mut per_rule: BTreeMap<String, Counts> = BTreeMap::new();
    let (mut time_a, mut time_k) = (Duration::ZERO, Duration::ZERO);

    for t in targets(path)? {
        if !t.dir.is_dir() {
            return Err(format!(
                "{} is missing; run `cargo xtask corpus fetch`",
                t.dir.display()
            ));
        }
        let (mut a, ta) = run_abaplint(bin, &t, &with_syntax_check(config))?;
        // the syntax check only tells which objects abaplint finds errors in
        let syntax_errors: HashSet<(String, String)> = a
            .iter()
            .filter(|f| f.rule == SYNTAX_CHECK)
            .filter_map(|f| object_key(&f.path))
            .collect();
        let syntax_errors = with_program_includes(&t.dir, syntax_errors);
        if kirigami_rules::find(SYNTAX_CHECK).is_none() {
            a.retain(|f| f.rule != SYNTAX_CHECK);
        }
        let (k, tk) = run_kirigami(&t, &imported.toml)?;
        time_a += ta;
        time_k += tk;
        let parser_errors: Vec<String> = a
            .iter()
            .filter(|f| f.rule == "parser_error" || f.rule == "structure")
            .map(|f| f.path.clone())
            .collect();
        let errors = AbaplintErrors {
            parser: &parser_errors,
            syntax: &syntax_errors,
        };
        let mut sources = Sources::default();
        let a = without_repeats(a);
        let (diffs, same) = differences(&a, &k);
        for f in a.iter().chain(&k) {
            per_rule.entry(f.rule.clone()).or_default();
        }
        for (rule, n) in same {
            per_rule.entry(rule.to_string()).or_default().same += n;
        }
        for d in &diffs {
            let hit = exceptions
                .exception
                .iter()
                .position(|e| matches(e, profile, &t.name, d, &errors, &mut sources, &t.dir));
            let c = per_rule.entry(d.finding.rule.clone()).or_default();
            match hit {
                Some(i) => {
                    used[i] += 1;
                    c.explained += 1;
                }
                None => {
                    c.open += 1;
                    let who = match d.side {
                        Side::Abaplint => "only abaplint",
                        Side::Kirigami => "only kirigami",
                    };
                    open.push(format!(
                        "[{profile}] {}/{}:{}: {who}: {} {}",
                        t.name, d.finding.path, d.finding.line, d.finding.rule, d.finding.message
                    ));
                }
            }
        }
        eprintln!(
            "{:<30} abaplint {:>5} ({:>6.0} ms)  kirigami {:>5} ({:>5.0} ms)",
            t.name,
            a.len(),
            ta.as_secs_f64() * 1e3,
            k.len(),
            tk.as_secs_f64() * 1e3
        );
    }

    println!(
        "{:<28} {:>6} {:>10} {:>6}",
        "rule", "same", "explained", "open"
    );
    for (rule, c) in &per_rule {
        println!("{rule:<28} {:>6} {:>10} {:>6}", c.same, c.explained, c.open);
    }
    println!(
        "time: abaplint {:.1} s, kirigami {:.2} s (engine only)",
        time_a.as_secs_f64(),
        time_k.as_secs_f64()
    );
    Ok(())
}
