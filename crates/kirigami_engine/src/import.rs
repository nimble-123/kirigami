//! `kirigami import`: translates an `abaplint.json` into a `kirigami.toml`
//! (FR-22, PRD G4).
//!
//! abaplint turns on only the rules its file names (unless
//! `global.applyUnspecifiedRules`), so the result extends `recommended` and
//! switches off every rule of that profile the file does not enable; with
//! `applyUnspecifiedRules` it extends `all`. Severities default to `error`
//! as in abaplint. Options are renamed from camelCase to snake_case and
//! kept if the kirigami rule knows them. abaplint replaces a rule's
//! defaults with the object in the file, so a boolean option the object
//! leaves out is off there and is written as `false`. What cannot be carried over is
//! written as a comment into the file and returned as a warning.

use crate::config::{Config, Profile};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

/// The result of an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The text of the `kirigami.toml`.
    pub toml: String,
    /// What could not be carried over, one line each.
    pub warnings: Vec<String>,
}

/// Why an `abaplint.json` cannot be imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError {
    pub message: String,
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ImportError {}

fn error(message: impl Into<String>) -> ImportError {
    ImportError {
        message: message.into(),
    }
}

/// Removes `//` and `/* */` comments and trailing commas outside of strings,
/// which abaplint accepts in its configuration.
pub fn strip_json_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        out.push(n);
                    }
                }
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            (',', _) => {
                // a comma before a closing bracket is dropped
                let rest: String = chars.clone().collect();
                let next = strip_json_comments_peek(&rest);
                if !matches!(next, Some('}') | Some(']')) {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// The next character after whitespace and comments.
fn strip_json_comments_peek(rest: &str) -> Option<char> {
    let mut s = rest;
    loop {
        s = s.trim_start();
        if let Some(r) = s.strip_prefix("//") {
            s = r.split_once('\n').map_or("", |(_, r)| r);
        } else if let Some(r) = s.strip_prefix("/*") {
            s = r.split_once("*/").map_or("", |(_, r)| r);
        } else {
            return s.chars().next();
        }
    }
}

/// `maxIssuesPerFile` → `max_issues_per_file`.
pub fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// abaplint's rule `exclude` entries are case-insensitive regular
/// expressions searched in the path (`/src/zfoo.prog.abap`). Plain paths
/// and the common `.*` become gitignore patterns; anything else is `None`.
pub fn exclude_pattern(regex: &str) -> Option<String> {
    let mut p = regex.trim();
    let anchored = p.starts_with('^');
    p = p.trim_start_matches('^');
    let end = p.ends_with('$');
    p = p.trim_end_matches('$');
    let p = p
        .replace("\\.", "\u{0}")
        .replace(".*", "*")
        .replace('\u{0}', ".");
    if p.is_empty()
        || p.chars().any(|c| {
            matches!(
                c,
                '(' | ')' | '[' | ']' | '{' | '}' | '|' | '+' | '?' | '\\' | '^' | '$'
            )
        })
    {
        return None;
    }
    let rooted = anchored || p.starts_with('/');
    let core = p.trim_start_matches('/');
    let mut pattern = String::new();
    if rooted {
        pattern.push('/');
    } else if core.contains('/') {
        pattern.push_str("**/");
    }
    if !rooted && !core.starts_with('*') {
        pattern.push('*');
    }
    pattern.push_str(core);
    if core.ends_with('/') {
        pattern.push_str("**");
    } else if !end && !core.ends_with('*') {
        pattern.push('*');
    }
    Some(pattern)
}

fn toml_value(value: &Value) -> Option<toml::Value> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => toml::Value::Integer(i),
            None => toml::Value::Float(n.as_f64()?),
        },
        Value::String(s) => toml::Value::String(s.clone()),
        Value::Array(a) => toml::Value::Array(a.iter().filter_map(toml_value).collect()),
        Value::Object(o) => toml::Value::Table(
            o.iter()
                .filter_map(|(k, v)| Some((k.clone(), toml_value(v)?)))
                .collect(),
        ),
    })
}

fn quote(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

fn severity(value: &Value) -> Option<&'static str> {
    match value.as_str()?.to_ascii_lowercase().as_str() {
        "error" => Some("error"),
        "warning" => Some("warning"),
        "info" => Some("info"),
        _ => None,
    }
}

/// abaplint's `global.skipGenerated…` switches and their keys in
/// `[skip_generated]`.
const SKIP_GENERATED: &[(&str, &str)] = &[
    ("skipGeneratedGatewayClasses", "gateway_classes"),
    ("skipGeneratedPersistentClasses", "persistent_classes"),
    ("skipGeneratedFunctionGroups", "function_groups"),
    ("skipGeneratedProxyClasses", "proxy_classes"),
    ("skipGeneratedProxyInterfaces", "proxy_interfaces"),
    ("skipGeneratedBOPFInterfaces", "bopf_interfaces"),
];

struct Writer {
    out: String,
    warnings: Vec<String>,
}

impl Writer {
    fn line(&mut self, line: impl AsRef<str>) {
        self.out.push_str(line.as_ref());
        self.out.push('\n');
    }

    /// A comment in the file and a warning.
    fn unsupported(&mut self, what: impl Into<String>) {
        let what = what.into();
        self.line(format!("# not imported: {what}"));
        self.warnings.push(what);
    }
}

/// Translates the text of an `abaplint.json`.
pub fn import(json: &str) -> Result<Imported, ImportError> {
    let value: Value = serde_json::from_str(&strip_json_comments(json))
        .map_err(|e| error(format!("abaplint.json is not valid JSON: {e}")))?;
    let root = value
        .as_object()
        .ok_or_else(|| error("abaplint.json must contain an object"))?;
    let global = root.get("global").and_then(Value::as_object);
    let syntax = root.get("syntax").and_then(Value::as_object);
    let rules = root.get("rules").and_then(Value::as_object);

    let mut w = Writer {
        out: String::new(),
        warnings: Vec::new(),
    };
    w.line("# kirigami.toml, imported from abaplint.json by `kirigami import`.");
    w.line("# abaplint runs only the rules it names; so does this file.");
    w.line("");

    let apply_all = global
        .and_then(|g| g.get("applyUnspecifiedRules"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let profile = if apply_all {
        Profile::All
    } else {
        Profile::Recommended
    };
    w.line(format!("extends = {}", quote(profile.as_str())));

    // syntax
    if let Some(syntax) = syntax {
        for (key, v) in syntax {
            match key.as_str() {
                "version" => match v.as_str().unwrap_or("") {
                    // abaplint's default version; kirigami has its own
                    "" => {}
                    "Cloud" => {
                        w.line("version = \"v816\"");
                        w.line("cloud = true");
                    }
                    s if s.parse::<kirigami_rules::Version>().is_ok() => {
                        w.line(format!("version = {}", quote(&s.to_ascii_lowercase())));
                    }
                    s if s.starts_with('v') && s < "v750" => {
                        w.line("version = \"v750\"");
                        w.unsupported(format!(
                            "syntax.version = {s}: kirigami checks S/4HANA code from v750 on"
                        ));
                    }
                    s => w.unsupported(format!("syntax.version = {s}")),
                },
                "errorNamespace" => match v.as_str() {
                    Some(ns) if ns == kirigami_rules::DEFAULT_ERROR_NAMESPACE => {}
                    Some(ns) => w.line(format!("error_namespace = {}", quote(ns))),
                    None => w.unsupported("syntax.errorNamespace".to_string()),
                },
                other => w.unsupported(format!("syntax.{other}")),
            }
        }
    }

    // global
    let mut exclude = Vec::new();
    // abaplint skips generated objects only when asked to, kirigami by default
    let mut skip: BTreeMap<&str, bool> = SKIP_GENERATED.iter().map(|(_, k)| (*k, false)).collect();
    if let Some(global) = global {
        for (key, v) in global {
            if let Some((_, name)) = SKIP_GENERATED.iter().find(|(a, _)| a == key) {
                skip.insert(name, v.as_bool().unwrap_or(false));
                continue;
            }
            match key.as_str() {
                "exclude" => {
                    exclude.extend(v.as_array().into_iter().flatten().filter_map(Value::as_str))
                }
                "applyUnspecifiedRules" => {}
                "files" => w.unsupported(format!(
                    "global.files = {v}: name the folders to check on the command line"
                )),
                other => w.unsupported(format!("global.{other}")),
            }
        }
    }
    if !exclude.is_empty() {
        let list: Vec<String> = exclude.iter().map(|e| quote(e)).collect();
        w.line(format!("exclude = [{}]", list.join(", ")));
    }
    if skip.values().any(|on| !on) {
        w.line("");
        w.line("[skip_generated]");
        for (_, name) in SKIP_GENERATED {
            if !skip[name] {
                w.line(format!("{name} = false"));
            }
        }
    }

    // dependencies
    let deps = root
        .get("dependencies")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !deps.is_empty() {
        w.line("");
        w.line("[dependencies]");
        let mut names = BTreeMap::<String, usize>::new();
        for dep in &deps {
            let url = dep
                .get("url")
                .and_then(Value::as_str)
                .filter(|u| !u.is_empty());
            let folder = dep.get("folder").and_then(Value::as_str);
            let base = url
                .and_then(|u| {
                    u.trim_end_matches('/')
                        .trim_end_matches(".git")
                        .rsplit('/')
                        .next()
                })
                .or_else(|| folder.and_then(|f| f.trim_matches('/').rsplit('/').next()))
                .filter(|n| !n.is_empty())
                .unwrap_or("dependency");
            let mut name: String = base
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let n = names.entry(name.clone()).or_default();
            *n += 1;
            if *n > 1 {
                name = format!("{name}_{n}");
            }
            match (url, folder) {
                (Some(url), _) => w.line(format!("{name} = {{ git = {} }}", quote(url))),
                (None, Some(folder)) => w.line(format!(
                    "{name} = {{ path = {} }}",
                    quote(folder.trim_start_matches('/'))
                )),
                (None, None) => w.unsupported(format!("dependency {dep} without url or folder")),
            }
            if let Some(files) = dep.get("files").and_then(Value::as_str) {
                w.line(format!(
                    "# abaplint read the files {files} of `{name}`; kirigami reads all abapGit files"
                ));
            }
        }
    }

    // rules
    let mut enabled = BTreeMap::new();
    let mut unknown = Vec::new();
    for (id, v) in rules.into_iter().flatten() {
        if kirigami_rules::find(id).is_none() {
            if !matches!(v, Value::Bool(false)) {
                unknown.push(id.clone());
            }
            continue;
        }
        enabled.insert(id.clone(), v.clone());
    }
    let profile_rules = profile.rules();
    let mut ids: Vec<&str> = kirigami_rules::all().iter().map(|e| e.meta.id).collect();
    ids.sort_unstable();
    for id in ids {
        let entry = kirigami_rules::find(id).ok_or_else(|| error("rule registry"))?;
        let in_profile = profile_rules.contains_key(id);
        match enabled.get(id) {
            None if apply_all => {}
            None | Some(Value::Bool(false)) | Some(Value::Null) => {
                if in_profile {
                    w.line("");
                    w.line(format!("[rules.{id}]"));
                    w.line("enabled = false");
                }
            }
            Some(v) => {
                w.line("");
                w.line(format!("[rules.{id}]"));
                let options = v.as_object().cloned().unwrap_or_default();
                let sev = options.get("severity").map_or(Some("error"), severity);
                match sev {
                    Some(s) => w.line(format!("severity = {}", quote(s))),
                    None => {
                        w.line("severity = \"error\"");
                        w.unsupported(format!(
                            "rules.{id}.severity = {}",
                            options.get("severity").unwrap_or(&Value::Null)
                        ));
                    }
                }
                let defaults = entry.defaults();
                let mut accepted = toml::Table::new();
                for (key, value) in &options {
                    match key.as_str() {
                        "severity" => {}
                        "exclude" => {
                            let mut patterns = Vec::new();
                            for p in value
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                            {
                                match exclude_pattern(p) {
                                    Some(g) => patterns.push(quote(&g)),
                                    None => w.unsupported(format!(
                                        "rules.{id}.exclude pattern {}: not a plain path",
                                        quote(p)
                                    )),
                                }
                            }
                            if !patterns.is_empty() {
                                w.line(format!("exclude = [{}]", patterns.join(", ")));
                            }
                        }
                        _ => {
                            let name = snake_case(key);
                            let Some(tv) = toml_value(value) else {
                                continue;
                            };
                            if !defaults.contains_key(&name) {
                                w.unsupported(format!("rules.{id}.{key} = {value}"));
                                continue;
                            }
                            let mut trial = accepted.clone();
                            trial.insert(name.clone(), tv.clone());
                            if entry.build(trial).is_err() {
                                w.unsupported(format!("rules.{id}.{key} = {value}: invalid value"));
                                continue;
                            }
                            // defaults are written only when they differ
                            if defaults.get(&name) != Some(&tv) {
                                w.line(format!("{name} = {tv}"));
                            }
                            accepted.insert(name, tv);
                        }
                    }
                }
                // `"rule": true` keeps the defaults; an object replaces them
                if v.is_object() {
                    for (name, default) in &defaults {
                        let given = options.keys().any(|k| snake_case(k) == *name);
                        if !given && *default == toml::Value::Boolean(true) {
                            w.line(format!("{name} = false"));
                        }
                    }
                }
            }
        }
    }
    if !unknown.is_empty() {
        w.line("");
        w.line("# Rules of abaplint that kirigami does not have yet:");
        let mut line = String::from("#");
        for id in &unknown {
            if line.len() + id.len() > 78 {
                w.line(&line);
                line = String::from("#");
            }
            let _ = write!(line, " {id}");
        }
        w.line(&line);
        w.warnings.push(format!(
            "{} rules that kirigami does not have yet (listed at the end of the file)",
            unknown.len()
        ));
    }

    // the result must load
    Config::from_toml(&w.out, ".")
        .map_err(|e| error(format!("the imported configuration does not load: {e}")))?;
    Ok(Imported {
        toml: w.out,
        warnings: w.warnings,
    })
}
