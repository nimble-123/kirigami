//! `kirigami.toml`, the built-in profiles and their resolution.

use abap_syntax::Severity;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use kirigami_rules::{Rule, RuleEntry, Settings, Version};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The file name of the configuration.
pub const CONFIG_FILE: &str = "kirigami.toml";

/// abaplint's configuration, read when there is no [`CONFIG_FILE`].
pub const ABAPLINT_FILE: &str = "abaplint.json";

/// A built-in profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Profile {
    /// Rules that find errors and clear problems; the default.
    #[default]
    Recommended,
    /// The Clean ABAP profile of abaplint-clean-code.
    Clean,
    /// Every rule with its default options.
    All,
}

impl Profile {
    pub const ALL: &'static [Profile] = &[Profile::Recommended, Profile::Clean, Profile::All];

    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Recommended => "recommended",
            Profile::Clean => "clean",
            Profile::All => "all",
        }
    }

    pub fn parse(s: &str) -> Option<Profile> {
        Profile::ALL.iter().copied().find(|p| p.as_str() == s)
    }

    /// The rule sections of the profile, as in `kirigami.toml`.
    pub fn rules(self) -> BTreeMap<String, toml::Table> {
        let source = match self {
            Profile::Recommended => include_str!("../profiles/recommended.toml"),
            Profile::Clean => include_str!("../profiles/clean.toml"),
            Profile::All => {
                return kirigami_rules::all()
                    .iter()
                    .map(|e| (e.meta.id.to_string(), toml::Table::new()))
                    .collect();
            }
        };
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            rules: BTreeMap<String, toml::Table>,
        }
        toml::from_str::<File>(source)
            .map(|f| f.rules)
            // korsai-ignore[silent-error]: the built-in profiles are part of the binary and tested
            .unwrap_or_default()
    }
}

/// Why a configuration cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub message: String,
}

impl ConfigError {
    fn new(message: impl Into<String>) -> ConfigError {
        ConfigError {
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    extends: Option<String>,
    version: Option<String>,
    cloud: Option<bool>,
    error_namespace: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    no_issues: Vec<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, RawDependency>,
    #[serde(default)]
    skip_generated: SkipGenerated,
    #[serde(default)]
    rules: BTreeMap<String, toml::Table>,
    catalog: Option<RawCatalog>,
}

/// `[catalog]`: the release catalog for `kirigami model`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCatalog {
    path: String,
}

/// Generated objects that are not checked (`[skip_generated]`), as
/// abaplint's `global.skipGenerated…`. All are skipped by default; their
/// files still feed the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SkipGenerated {
    /// Gateway classes: `*_MPC` and `*_DPC` of the push model, SADL exposure.
    pub gateway_classes: bool,
    /// Persistent classes and their agents (class category 10 and 11).
    pub persistent_classes: bool,
    /// Function groups of maintenance views (the area of a `TOBJ`).
    pub function_groups: bool,
    /// Proxy classes (`CLSPROXY` in the metadata).
    pub proxy_classes: bool,
    /// Proxy interfaces (`CLSPROXY` in the metadata).
    pub proxy_interfaces: bool,
    /// BOPF constants interfaces (`INTERFACES /bobf/if_lib_constants`).
    pub bopf_interfaces: bool,
}

impl Default for SkipGenerated {
    fn default() -> SkipGenerated {
        SkipGenerated {
            gateway_classes: true,
            persistent_classes: true,
            function_groups: true,
            proxy_classes: true,
            proxy_interfaces: true,
            bopf_interfaces: true,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDependency {
    path: Option<String>,
    git: Option<String>,
    rev: Option<String>,
}

/// Where knowledge about objects outside the project comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dependency {
    /// A folder with abapGit files, absolute or relative to the root.
    Path { name: String, path: PathBuf },
    /// A Git repository at a revision.
    Git {
        name: String,
        url: String,
        rev: Option<String>,
    },
}

/// A rule as the configuration enables it.
pub struct ActiveRule {
    pub entry: &'static RuleEntry,
    pub rule: Box<dyn Rule>,
    pub severity: Severity,
    /// The options as configured (profile and file merged), without the
    /// keys the engine handles.
    pub options: toml::Table,
    exclude: Option<Gitignore>,
}

impl fmt::Debug for ActiveRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActiveRule")
            .field("id", &self.entry.meta.id)
            .field("severity", &self.severity)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl ActiveRule {
    /// A rule with its severity, without options or exclusions; for tests
    /// and tools that configure rules themselves.
    pub fn new(entry: &'static RuleEntry, rule: Box<dyn Rule>, severity: Severity) -> ActiveRule {
        ActiveRule {
            entry,
            rule,
            severity,
            options: toml::Table::new(),
            exclude: None,
        }
    }

    /// Whether the rule's exclusion patterns match a path relative to the
    /// root.
    pub fn excludes(&self, rel: &str) -> bool {
        self.exclude.as_ref().is_some_and(|g| matches(g, rel))
    }
}

/// A resolved configuration: profile, overrides and the built rules.
#[derive(Debug)]
pub struct Config {
    /// The directory of `kirigami.toml`, or the working directory without
    /// one; exclusion patterns are relative to it.
    pub root: PathBuf,
    /// The file the configuration was read from.
    pub file: Option<PathBuf>,
    pub profile: Profile,
    pub settings: Settings,
    /// What to check when the command line names nothing, relative to the
    /// root.
    pub paths: Vec<String>,
    pub exclude: Vec<String>,
    /// Files that are read and indexed but report nothing (abaplint's
    /// `global.noIssues`), in the gitignore style.
    pub no_issues: Vec<String>,
    pub dependencies: Vec<Dependency>,
    pub skip_generated: SkipGenerated,
    /// The enabled rules, sorted by ID.
    pub rules: Vec<ActiveRule>,
    /// What an `abaplint.json` read in place of a `kirigami.toml` could not
    /// carry over, one line each.
    pub import_warnings: Vec<String>,
    /// Whether the configuration sets `version`; otherwise
    /// `settings.version` is the default.
    pub version_set: bool,
    /// The release catalog for `kirigami model` (`[catalog] path`),
    /// relative to the root.
    pub catalog: Option<PathBuf>,
    exclude_matcher: Option<Gitignore>,
    no_issues_matcher: Option<Gitignore>,
}

impl Config {
    /// The configuration without a file: profile `recommended`.
    pub fn default_for(root: impl Into<PathBuf>) -> Config {
        // korsai-ignore[silent-error]: an empty configuration is always valid
        Config::from_toml("", root).unwrap_or_else(|_| Config::empty(PathBuf::new()))
    }

    fn empty(root: PathBuf) -> Config {
        Config {
            root,
            file: None,
            profile: Profile::Recommended,
            settings: Settings::default(),
            paths: Vec::new(),
            exclude: Vec::new(),
            no_issues: Vec::new(),
            dependencies: Vec::new(),
            skip_generated: SkipGenerated::default(),
            rules: Vec::new(),
            import_warnings: Vec::new(),
            version_set: false,
            catalog: None,
            exclude_matcher: None,
            no_issues_matcher: None,
        }
    }

    /// Reads a configuration from a file; its directory is the root. A
    /// `*.json` file is an abaplint configuration and is imported as
    /// `kirigami import` would; what it cannot carry over is in
    /// [`Config::import_warnings`].
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::new(format!("cannot read {}: {e}", path.display())))?;
        let root = path
            .parent()
            .map(Path::to_path_buf)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from("."));
        let in_context =
            |e: &dyn fmt::Display| ConfigError::new(format!("{}: {e}", path.display()));
        let is_json = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let mut config = if is_json {
            let imported = crate::import::import(&text).map_err(|e| {
                in_context(&format!(
                    "{e} (kirigami reads a .json file as abaplint configuration, see `kirigami import`)"
                ))
            })?;
            let mut config = Config::from_toml(&imported.toml, root).map_err(|e| in_context(&e))?;
            config.import_warnings = imported.warnings;
            config
        } else {
            Config::from_toml(&text, root).map_err(|e| in_context(&e))?
        };
        config.file = Some(path.to_path_buf());
        Ok(config)
    }

    /// Searches `kirigami.toml` in `start` and its parents.
    pub fn discover(start: &Path) -> Option<PathBuf> {
        let start = std::path::absolute(start).ok()?;
        start
            .ancestors()
            .map(|d| d.join(CONFIG_FILE))
            .find(|p| p.is_file())
    }

    /// Searches `abaplint.json` in `start` and its parents.
    pub fn discover_abaplint(start: &Path) -> Option<PathBuf> {
        let start = std::path::absolute(start).ok()?;
        start
            .ancestors()
            .map(|d| d.join(ABAPLINT_FILE))
            .find(|p| p.is_file())
    }

    /// The configuration for `start`: the nearest `kirigami.toml` in it or
    /// its parents. Without one, and with `abaplint`, the nearest
    /// `abaplint.json` is imported into a `kirigami.toml` beside it, which
    /// is then used; if that file cannot be written, the import is used
    /// from memory. Without either, the profile `recommended` with `root`.
    pub fn resolve(start: &Path, abaplint: bool, root: &Path) -> Result<Resolved, ConfigError> {
        if let Some(file) = Config::discover(start) {
            return Ok(Resolved::plain(Config::load(&file)?));
        }
        let Some(json) = abaplint.then(|| Config::discover_abaplint(start)).flatten() else {
            return Ok(Resolved::plain(Config::default_for(root)));
        };
        let text = std::fs::read_to_string(&json)
            .map_err(|e| ConfigError::new(format!("cannot read {}: {e}", json.display())))?;
        let imported = crate::import::import(&text)
            .map_err(|e| ConfigError::new(format!("{}: {e}", json.display())))?;
        let target = json.with_file_name(CONFIG_FILE);
        match std::fs::write(&target, &imported.toml) {
            Ok(()) => Ok(Resolved {
                config: Config::load(&target)?,
                imported_from: Some(json),
                written: Some(target),
                warnings: imported.warnings,
                write_error: None,
            }),
            Err(e) => {
                let mut config = Config::load(&json)?;
                let warnings = std::mem::take(&mut config.import_warnings);
                Ok(Resolved {
                    config,
                    imported_from: Some(json),
                    written: None,
                    warnings,
                    write_error: Some(format!("cannot write {}: {e}", target.display())),
                })
            }
        }
    }

    /// Resolves a configuration from TOML text.
    pub fn from_toml(text: &str, root: impl Into<PathBuf>) -> Result<Config, ConfigError> {
        let raw: RawConfig =
            toml::from_str(text).map_err(|e| ConfigError::new(e.message().trim().to_string()))?;
        let mut config = Config::empty(root.into());
        if let Some(name) = &raw.extends {
            config.profile = Profile::parse(name).ok_or_else(|| {
                ConfigError::new(format!(
                    "unknown profile `{name}` in `extends`, expected recommended, clean or all"
                ))
            })?;
        }
        if let Some(v) = &raw.version {
            config.settings.version = v.parse::<Version>().map_err(ConfigError::new)?;
            config.version_set = true;
        }
        config.catalog = raw.catalog.map(|c| PathBuf::from(c.path));
        config.settings.cloud = raw.cloud.unwrap_or(false);
        if let Some(ns) = &raw.error_namespace {
            config.settings.error_namespace =
                kirigami_rules::Namespace::new(ns).map_err(ConfigError::new)?;
        }
        config.paths = raw.paths;
        config.exclude_matcher = matcher(&raw.exclude, "exclude")?;
        config.exclude = raw.exclude;
        config.no_issues_matcher = matcher(&raw.no_issues, "no_issues")?;
        config.no_issues = raw.no_issues;
        config.skip_generated = raw.skip_generated;
        for (name, dep) in raw.dependencies {
            config.dependencies.push(match (dep.path, dep.git) {
                (Some(path), None) => Dependency::Path {
                    name,
                    path: PathBuf::from(path),
                },
                (None, Some(url)) => Dependency::Git {
                    name,
                    url,
                    rev: dep.rev,
                },
                _ => {
                    return Err(ConfigError::new(format!(
                        "dependency `{name}` needs either `path` or `git`"
                    )));
                }
            });
        }

        let mut tables = config.profile.rules();
        for (id, table) in raw.rules {
            if kirigami_rules::find(&id).is_none() {
                return Err(unknown_rule(&id));
            }
            tables.entry(id).or_default().extend(table);
        }
        for (id, mut table) in tables {
            let entry = kirigami_rules::find(&id).ok_or_else(|| unknown_rule(&id))?;
            let enabled = take_bool(&mut table, &id, "enabled")?.unwrap_or(true);
            let severity = match table.remove("severity") {
                None => entry.meta.severity,
                Some(toml::Value::String(s)) => parse_severity(&s).ok_or_else(|| {
                    ConfigError::new(format!(
                        "rules.{id}.severity: unknown severity `{s}`, expected error, warning or info"
                    ))
                })?,
                Some(_) => {
                    return Err(ConfigError::new(format!(
                        "rules.{id}.severity must be a string"
                    )));
                }
            };
            let exclude = match table.remove("exclude") {
                None => Vec::new(),
                Some(v) => v.try_into::<Vec<String>>().map_err(|_| {
                    ConfigError::new(format!("rules.{id}.exclude must be a list of strings"))
                })?,
            };
            let rule = entry
                .build(table.clone())
                .map_err(|e| ConfigError::new(format!("rules.{id}: {e}")))?;
            if !enabled {
                continue;
            }
            config.rules.push(ActiveRule {
                entry,
                rule,
                severity,
                options: table,
                exclude: matcher(&exclude, &format!("rules.{id}.exclude"))?,
            });
        }
        config.rules.sort_by_key(|r| r.entry.meta.id);
        Ok(config)
    }

    /// Whether the global exclusion patterns match a path relative to the
    /// root (a file, or a directory with `is_dir`).
    pub fn excludes(&self, rel: &str, is_dir: bool) -> bool {
        self.exclusion().excludes(rel, is_dir)
    }

    /// Whether a file (a path relative to the root) is read but reports
    /// nothing (`no_issues`).
    pub fn reports_nothing(&self, rel: &str) -> bool {
        self.no_issues_matcher
            .as_ref()
            .is_some_and(|g| matches(g, rel))
    }

    /// The global exclusion patterns, detached from the configuration.
    pub fn exclusion(&self) -> Exclusion {
        Exclusion(self.exclude_matcher.clone())
    }

    /// The enabled rule with this ID.
    pub fn rule(&self, id: &str) -> Option<&ActiveRule> {
        self.rules.iter().find(|r| r.entry.meta.id == id)
    }
}

/// The outcome of [`Config::resolve`].
#[derive(Debug)]
pub struct Resolved {
    pub config: Config,
    /// The `abaplint.json` that was imported, if any.
    pub imported_from: Option<PathBuf>,
    /// The `kirigami.toml` the import wrote.
    pub written: Option<PathBuf>,
    /// What the import could not carry over, one line each.
    pub warnings: Vec<String>,
    /// Why the `kirigami.toml` could not be written; the import is then
    /// used from memory.
    pub write_error: Option<String>,
}

impl Resolved {
    fn plain(config: Config) -> Resolved {
        Resolved {
            config,
            imported_from: None,
            written: None,
            warnings: Vec::new(),
            write_error: None,
        }
    }
}

/// Exclusion patterns in the gitignore style.
#[derive(Debug, Clone)]
pub struct Exclusion(Option<Gitignore>);

impl Exclusion {
    /// Whether the patterns match a path relative to the root (a file, or
    /// a directory with `is_dir`).
    pub fn excludes(&self, rel: &str, is_dir: bool) -> bool {
        !Path::new(rel).has_root()
            && self
                .0
                .as_ref()
                .is_some_and(|g| g.matched_path_or_any_parents(rel, is_dir).is_ignore())
    }
}

fn matches(g: &Gitignore, rel: &str) -> bool {
    !Path::new(rel).has_root() && g.matched_path_or_any_parents(rel, false).is_ignore()
}

/// Patterns in the gitignore style, matched against paths relative to the
/// root.
fn matcher(patterns: &[String], key: &str) -> Result<Option<Gitignore>, ConfigError> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut b = GitignoreBuilder::new("");
    for p in patterns {
        b.add_line(None, p)
            .map_err(|e| ConfigError::new(format!("{key}: invalid pattern `{p}`: {e}")))?;
    }
    b.build()
        .map(Some)
        .map_err(|e| ConfigError::new(format!("{key}: {e}")))
}

fn take_bool(table: &mut toml::Table, id: &str, key: &str) -> Result<Option<bool>, ConfigError> {
    match table.remove(key) {
        None => Ok(None),
        Some(toml::Value::Boolean(b)) => Ok(Some(b)),
        Some(_) => Err(ConfigError::new(format!(
            "rules.{id}.{key} must be true or false"
        ))),
    }
}

/// Reads a severity name.
pub fn parse_severity(s: &str) -> Option<Severity> {
    match s {
        "error" => Some(Severity::Error),
        "warning" => Some(Severity::Warning),
        "info" => Some(Severity::Info),
        _ => None,
    }
}

fn unknown_rule(id: &str) -> ConfigError {
    let nearest = kirigami_rules::all()
        .iter()
        .map(|e| (distance(id, e.meta.id), e.meta.id))
        .min();
    match nearest {
        Some((d, near)) if d <= 3.max(id.len() / 3) => {
            ConfigError::new(format!("unknown rule `{id}`, did you mean `{near}`?"))
        }
        _ => ConfigError::new(format!(
            "unknown rule `{id}`; `kirigami rules` lists all rules"
        )),
    }
}

/// Levenshtein distance.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}
