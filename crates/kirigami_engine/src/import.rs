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

/// The warning for abaplint's `check_syntax`, which kirigami does not have
/// (ADR 0004).
pub const CHECK_SYNTAX: &str = "rules.check_syntax: kirigami has no full syntax and type check; \
     unknown variables, types and methods are not reported (use abaplint for that, see ADR 0004)";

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

/// `maxIssuesPerFile` → `max_issues_per_file`; a run of capitals is one
/// word (`exitFromSQL` → `exit_from_sql`, `skipBOPFInterfaces` →
/// `skip_bopf_interfaces`).
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev = i.checked_sub(1).map(|j| chars[j]);
            let next = chars.get(i + 1).copied();
            let starts_word = match prev {
                None | Some('_') => false,
                Some(p) if p.is_ascii_lowercase() || p.is_ascii_digit() => true,
                Some(p) => p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()),
            };
            if starts_word {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `max_statements` → `maxStatements`, for messages that name abaplint's
/// option.
fn camel_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// The options a rule accepts: those with defaults and those its
/// documentation names (such as the per-type patterns of `object_naming`).
fn option_names(entry: &kirigami_rules::RuleEntry, defaults: &toml::Table) -> Vec<String> {
    let mut names: Vec<String> = defaults.keys().cloned().collect();
    let per_type: &[&str] = if entry.meta.id == "object_naming" {
        kirigami_rules::rules::object_naming::OBJECT_TYPES
    } else {
        &[]
    };
    let documented = entry
        .meta
        .options
        .iter()
        .flat_map(|doc| doc.name.split(',').map(str::trim));
    for name in documented.chain(per_type.iter().copied()) {
        if !name.is_empty() && !name.starts_with('<') && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// The kirigami name of an abaplint option. Names are compared without
/// case and underscores, so `exitFromSQL` finds `exit_from_sql`.
pub fn option_name<'a>(key: &str, names: &'a [String]) -> Option<&'a str> {
    let key = key.replace('_', "").to_ascii_lowercase();
    names
        .iter()
        .find(|n| n.replace('_', "").eq_ignore_ascii_case(&key))
        .map(String::as_str)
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
    // abaplint searches the regex in the path (`/src/zfoo.prog.abap`): only
    // `^` anchors it, a leading `/` starts a folder or file name anywhere
    let segment = !anchored && p.starts_with('/');
    let rooted = anchored;
    let core = p.trim_start_matches('/');
    let mut pattern = String::new();
    if rooted {
        pattern.push('/');
    } else if segment || core.contains('/') {
        pattern.push_str("**/");
    }
    if !rooted && !segment && !core.starts_with('*') {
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

/// A string or the strings of an array.
fn strings(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        _ => v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect(),
    }
}

/// The folder of a `global.files` glob and the rest: `/src/**/*.*` is
/// `src` and `**/*.*`.
fn files_folder(glob: &str) -> (&str, &str) {
    let g = glob.trim_start_matches("./").trim_start_matches('/');
    let mut end = 0;
    while let Some(slash) = g[end..].find('/') {
        if g[end..end + slash].contains(['*', '?', '[', '{']) {
            break;
        }
        end += slash + 1;
    }
    let folder = g[..end].trim_end_matches('/');
    (if folder.is_empty() { "." } else { folder }, &g[end..])
}

/// `syntax.version`: a release (`v757`), `Cloud`, or an object with
/// `release` and `language`.
fn version(w: &mut Writer, v: &Value) {
    let (release, cloud) = match v {
        Value::String(s) if s == "Cloud" => ("v816".to_string(), true),
        Value::String(s) => (s.clone(), false),
        Value::Object(o) => {
            let release = o
                .get("release")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let cloud = match o.get("language").and_then(Value::as_str) {
                Some(l) if l.eq_ignore_ascii_case("cloud") => true,
                None | Some("") => false,
                Some(l) if l.eq_ignore_ascii_case("normal") => false,
                Some(l) => {
                    w.unsupported(format!("syntax.version.language = {}", quote(l)));
                    false
                }
            };
            for key in o
                .keys()
                .filter(|k| !matches!(k.as_str(), "release" | "language"))
            {
                w.unsupported(format!("syntax.version.{key}"));
            }
            (release, cloud)
        }
        Value::Null => return,
        other => {
            w.unsupported(format!("syntax.version = {other}"));
            return;
        }
    };
    let newest = kirigami_rules::Version::ALL[kirigami_rules::Version::ALL.len() - 1].as_str();
    match release.as_str() {
        // abaplint's default version; kirigami has its own
        "" => {}
        s if s.parse::<kirigami_rules::Version>().is_ok() => {
            w.line(format!("version = {}", quote(&s.to_ascii_lowercase())));
        }
        s if s.starts_with('v') && s < "v750" => {
            w.line("version = \"v750\"");
            w.unsupported(format!(
                "syntax.version = {s}: kirigami checks S/4HANA code from v750 on"
            ));
        }
        s if s.eq_ignore_ascii_case("newest") || (s.starts_with('v') && s > newest) => {
            w.line(format!("version = {}", quote(newest)));
            w.unsupported(format!(
                "syntax.version = {s}: kirigami knows releases up to {newest} and checks with that"
            ));
        }
        s => w.unsupported(format!("syntax.version = {s}")),
    }
    if cloud {
        w.line("cloud = true");
    }
}

/// What abaplint does when the object of a rule leaves out an option that
/// is not a boolean: the option is `undefined` there.
enum Unset {
    /// The rule behaves as with the default.
    Same,
    /// The rule reports nothing.
    Inert,
    /// abaplint stops with an error.
    Fails,
    /// The rule behaves differently, or it is not known how.
    Differs,
}

/// Measured with abaplint 2.120.146 on four repositories of the corpus:
/// each option left out on its own, against `"rule": true`. Options the
/// measurement could not tell (no findings either way) count as differing.
fn unset_option(rule: &str, option: &str) -> Unset {
    let key = option.replace('_', "");
    let find = |table: &[(&str, &str)]| {
        table
            .iter()
            .any(|(r, o)| *r == rule && o.eq_ignore_ascii_case(&key))
    };
    if find(UNSET_INERT) {
        Unset::Inert
    } else if find(UNSET_FAILS) {
        Unset::Fails
    } else if find(UNSET_SAME) {
        Unset::Same
    } else {
        Unset::Differs
    }
}

/// Options without which the rule reports nothing in abaplint.
const UNSET_INERT: &[(&str, &str)] = &[
    ("function_module_parameter_names", "importing"),
    ("function_module_recommendations", "recommendations"),
    ("line_length", "length"),
    ("nesting", "depth"),
    ("reduce_procedural_code", "maxStatements"),
    ("sequential_blank", "lines"),
    ("short_case", "length"),
    ("types_naming", "pattern"),
];

/// Options without which abaplint stops with an error.
const UNSET_FAILS: &[(&str, &str)] = &[
    ("cds_naming", "abstractEntity"),
    ("cds_naming", "basicInterfaceView"),
    ("cds_naming", "basicRestrictedReuseView"),
    ("cds_naming", "compositeInterfaceView"),
    ("cds_naming", "compositeRestrictedReuseView"),
    ("cds_naming", "consumptionView"),
    ("cds_naming", "derivationFunction"),
    ("cds_naming", "extensionIncludeView"),
    ("cds_naming", "privateView"),
    ("cds_naming", "remoteAPIView"),
    ("cds_naming", "viewExtend"),
    ("forbidden_pseudo_and_pragma", "pragmas"),
    ("forbidden_pseudo_and_pragma", "pseudo"),
    ("prefer_pragmas", "check"),
    ("preferred_compare_operator", "badOperators"),
];

/// Options whose absence changes nothing in abaplint.
const UNSET_SAME: &[(&str, &str)] = &[
    ("change_if_to_case", "skipNames"),
    ("check_comments", "maxIssuesPerFile"),
    ("class_attribute_names", "constants"),
    ("class_attribute_names", "ignoreNames"),
    ("class_attribute_names", "ignorePatterns"),
    ("class_attribute_names", "patternKind"),
    ("cyclic_oo", "skip"),
    ("cyclomatic_complexity", "max"),
    ("double_space", "skipKeywords"),
    ("dynamic_where_empty", "ignoreTables"),
    ("function_module_parameter_names", "changing"),
    ("function_module_parameter_names", "exporting"),
    ("function_module_parameter_names", "ignoreNames"),
    ("function_module_parameter_names", "ignorePatterns"),
    ("function_module_parameter_names", "patternKind"),
    ("function_module_parameter_names", "tables"),
    ("indentation", "maxIssuesPerFile"),
    ("intf_referencing_clas", "allow"),
    ("keyword_case", "ignoreKeywords"),
    ("keyword_case", "maxIssuesPerFile"),
    ("keyword_case", "style"),
    ("line_break_multiple_parameters", "count"),
    ("line_length", "maxIssuesPerFile"),
    ("local_class_naming", "ignoreNames"),
    ("local_class_naming", "ignorePatterns"),
    ("local_class_naming", "patternKind"),
    ("local_variable_names", "ignoreNames"),
    ("local_variable_names", "ignorePatterns"),
    ("local_variable_names", "patternKind"),
    ("method_parameter_names", "ignoreNames"),
    ("method_parameter_names", "ignorePatterns"),
    ("method_parameter_names", "patternKind"),
    ("no_prefixes", "maxIssuesPerFile"),
    ("no_prefixes", "statics"),
    ("object_naming", "ignoreNames"),
    ("object_naming", "ignorePatterns"),
    ("object_naming", "patternKind"),
    ("pragma_style", "style"),
    ("prefer_raise_message", "ignoreExceptionClasses"),
    ("short_case", "allow"),
    ("unnecessary_chaining", "maxIssuesPerFile"),
    ("unused_types", "skipNames"),
    ("unused_variables", "skipNames"),
    ("xml_consistency", "dataElementSeverity"),
    ("xml_consistency", "textAndTranslationLengthSeverity"),
    ("xml_consistency", "transparentTableSeverity"),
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
                "version" => version(&mut w, v),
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
    let mut no_issues = Vec::new();
    let mut paths = Vec::new();
    // abaplint skips generated objects only when asked to, kirigami by default
    let mut skip: BTreeMap<&str, bool> = SKIP_GENERATED.iter().map(|(_, k)| (*k, false)).collect();
    if let Some(global) = global {
        for (key, v) in global {
            if let Some((_, name)) = SKIP_GENERATED.iter().find(|(a, _)| a == key) {
                skip.insert(name, v.as_bool().unwrap_or(false));
                continue;
            }
            match key.as_str() {
                "exclude" | "noIssues" => {
                    let target = if key == "exclude" {
                        &mut exclude
                    } else {
                        &mut no_issues
                    };
                    for p in strings(v) {
                        match exclude_pattern(p) {
                            Some(g) => target.push(g),
                            None => w.unsupported(format!(
                                "global.{key} pattern {}: not a plain path",
                                quote(p)
                            )),
                        }
                    }
                }
                "applyUnspecifiedRules" => {}
                "files" => {
                    for glob in strings(v) {
                        let (folder, rest) = files_folder(glob);
                        if !matches!(rest, "**/*.*" | "**/*" | "**") {
                            w.unsupported(format!(
                                "global.files = {}: kirigami checks every abapGit file in {}",
                                quote(glob),
                                if folder == "." { "the folder" } else { folder }
                            ));
                        }
                        if !paths.contains(&folder) {
                            paths.push(folder);
                        }
                    }
                }
                other => w.unsupported(format!("global.{other}")),
            }
        }
    }
    let list = |items: &[String]| -> String {
        items
            .iter()
            .map(|e| quote(e))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !paths.is_empty() && paths != ["."] {
        let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        w.line(format!("paths = [{}]", list(&paths)));
    }
    if !exclude.is_empty() {
        w.line(format!("exclude = [{}]", list(&exclude)));
    }
    if !no_issues.is_empty() {
        w.line(format!("no_issues = [{}]", list(&no_issues)));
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
                let names = option_names(entry, &defaults);
                let mut accepted = toml::Table::new();
                let mut given = Vec::new();
                for (key, value) in &options {
                    match key.as_str() {
                        "severity" => {}
                        "exclude" => {
                            let mut patterns = Vec::new();
                            for p in strings(value) {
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
                            let Some(name) = option_name(key, &names) else {
                                w.unsupported(format!("rules.{id}.{key} = {value}"));
                                continue;
                            };
                            // abaplint looks the pattern up by the type in lower case
                            if id == "object_naming"
                                && key.chars().any(|c| c.is_ascii_uppercase())
                                && !defaults.contains_key(name)
                            {
                                w.unsupported(format!(
                                    "rules.{id}.{key} = {value}: abaplint ignores it, object types are written in lower case"
                                ));
                                continue;
                            }
                            given.push(name.to_string());
                            let Some(tv) = toml_value(value) else {
                                continue;
                            };
                            let mut trial = accepted.clone();
                            trial.insert(name.to_string(), tv.clone());
                            if entry.build(trial).is_err() {
                                w.unsupported(format!("rules.{id}.{key} = {value}: invalid value"));
                                continue;
                            }
                            // defaults are written only when they differ
                            if defaults.get(name) != Some(&tv) {
                                w.line(format!("{name} = {tv}"));
                            }
                            accepted.insert(name.to_string(), tv);
                        }
                    }
                }
                // `"rule": true` keeps the defaults; an object replaces them
                if v.is_object() {
                    let mut inert = Vec::new();
                    for (name, default) in &defaults {
                        if given.iter().any(|g| g == name) {
                            continue;
                        }
                        match default {
                            toml::Value::Boolean(true) => w.line(format!("{name} = false")),
                            toml::Value::Boolean(false) => {}
                            _ => match unset_option(id, name) {
                                Unset::Same => {}
                                Unset::Inert => inert.push(camel_case(name)),
                                Unset::Fails => w.unsupported(format!(
                                    "rules.{id}.{}: abaplint stops with an error without the option, kirigami uses {default}",
                                    camel_case(name)
                                )),
                                Unset::Differs => w.unsupported(format!(
                                    "rules.{id}.{}: abaplint leaves the option unset, kirigami uses {default}",
                                    camel_case(name)
                                )),
                            },
                        }
                    }
                    if id == "object_naming" && !given.iter().any(|g| !defaults.contains_key(g)) {
                        inert.push("the patterns of all object types".to_string());
                    }
                    if !inert.is_empty() {
                        w.line("enabled = false");
                        w.unsupported(format!(
                            "rules.{id}: off, abaplint reports nothing without {}",
                            inert.join(", ")
                        ));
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
        if unknown.iter().any(|id| id == "check_syntax") {
            w.warnings.push(CHECK_SYNTAX.to_string());
        }
    }

    // the result must load
    Config::from_toml(&w.out, ".")
        .map_err(|e| error(format!("the imported configuration does not load: {e}")))?;
    Ok(Imported {
        toml: w.out,
        warnings: w.warnings,
    })
}
