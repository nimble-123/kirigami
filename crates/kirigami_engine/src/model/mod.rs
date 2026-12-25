//! `kirigami model`: a machine-readable model of a project (FR-36).
//!
//! The model lists what kirigami knows about the objects of a project
//! beyond findings: packages, size and parse statistics, per-procedure
//! metrics, references between objects, CDS and access-control facts,
//! reachability from entry points and security facts. Tools that assess a
//! whole repository read it instead of parsing ABAP themselves.
//!
//! The output is deterministic: the same input gives the same bytes. Its
//! JSON schema is `docs/schema/model.schema.json`; the field `version`
//! changes only with an incompatible change (see DESIGN, chapter on
//! outputs).

mod cache;
mod catalog;
mod cds;
mod facts;
mod metrics;
mod packages;
mod reach;
mod refs;
mod security;
pub mod statements;

use crate::config::Config;
use crate::run::{Input, Workspace};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub use cache::prepare_dir as prepare_cache_dir;
pub use catalog::{Catalog, CatalogEntry};

/// The version of the model's JSON schema.
pub const MODEL_SCHEMA_VERSION: u32 = 1;

/// What `kirigami model` adds to the model and how it runs.
#[derive(Debug, Clone, Default)]
pub struct ModelOptions {
    /// Add the statement stream of every file (`--statements`).
    pub statements: bool,
    /// Store and reuse per-file facts in this folder (`--cache-dir`).
    pub cache_dir: Option<PathBuf>,
    /// Only report these objects (with the objects that reference them);
    /// paths relative to the configuration root, with `/`
    /// (`--changed-since`).
    pub changed: Option<Vec<String>>,
    /// The revision `changed` was computed from, for the output.
    pub changed_since: Option<String>,
    /// The name of the package of the topmost `package.devc.xml`, from
    /// which the names of subpackages with abapGit's prefix folder logic
    /// follow (`--root-package`).
    pub root_package: Option<String>,
    /// The release catalog, already read.
    pub catalog: Option<Catalog>,
    /// The path of the catalog as given, for the output.
    pub catalog_path: Option<String>,
}

/// The model of a project.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Model {
    /// The version of the schema, [`MODEL_SCHEMA_VERSION`].
    pub version: u32,
    /// The version of kirigami that wrote the model.
    pub kirigami: String,
    pub syntax_version: SyntaxVersion,
    pub totals: Totals,
    pub packages: Vec<packages::Package>,
    pub objects: Vec<ObjectFacts>,
    pub references: Vec<refs::Reference>,
    pub reachability: reach::Reachability,
    pub security_facts: security::SecurityFacts,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog: Option<catalog::CatalogReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<Changed>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statements: Option<Vec<statements::FileStatements>>,
}

/// The ABAP language version the model was built for and where it came
/// from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyntaxVersion {
    pub version: String,
    /// `config` when the configuration sets it, else `default`.
    pub source: String,
    /// The name of the configuration file, in the root.
    pub config: Option<String>,
}

/// Sums over the reported objects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub objects: u32,
    pub files: u32,
    pub lines: Lines,
    pub statements: u32,
    /// Statements the parser could not classify (kind `Unknown`).
    pub unknown_statements: u32,
    /// Syntax errors of the parsers.
    pub parse_errors: u32,
}

/// The lines of a source: with code, with comments only, blank.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines {
    pub code: u32,
    pub comment: u32,
    pub blank: u32,
}

impl std::ops::AddAssign for Lines {
    fn add_assign(&mut self, o: Lines) {
        self.code += o.code;
        self.comment += o.comment;
        self.blank += o.blank;
    }
}

/// An object as `TYPE` and name, both in upper case.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ObjectKey {
    #[serde(rename = "type")]
    pub object_type: String,
    pub name: String,
}

/// What the model says about one object.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObjectFacts {
    #[serde(rename = "type")]
    pub object_type: String,
    pub name: String,
    /// The `id` of its package in [`Model::packages`].
    pub package: Option<String>,
    /// Its files, relative to the root, sorted.
    pub files: Vec<String>,
    pub lines: Lines,
    pub methods: u32,
    pub forms: u32,
    pub function_modules: u32,
    pub statements: u32,
    pub unknown_statements: u32,
    pub parse_errors: u32,
    /// Why the object is an entry point, if it is one.
    pub entry_point: Option<String>,
    /// `reachable`, `unreachable` or `unknown`.
    pub reachability: String,
    /// Its methods, forms and function modules.
    pub procedures: Vec<metrics::Procedure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cds: Option<cds::CdsFacts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dcl: Option<cds::DclFacts>,
}

/// What `--changed-since` selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub since: Option<String>,
    /// The changed objects.
    pub objects: Vec<ObjectKey>,
    /// The objects that reference a changed object, directly or not.
    pub dependents: Vec<ObjectKey>,
}

impl Workspace {
    /// The model of the project's files.
    pub fn model(&self, config: &Config, options: &ModelOptions) -> Model {
        let registry = &self.registry;
        let index = refs::Index::new(registry);
        let cache = options
            .cache_dir
            .as_ref()
            .map(|d| cache::Cache::new(d.clone(), options.statements));
        let per_file: Vec<facts::FileFacts> = self
            .entries
            .par_iter()
            .enumerate()
            .filter(|(_, e)| !e.parsed.input.dependency)
            .map(|(id, e)| {
                let local = || facts::local(&e.parsed, options.statements);
                let local = match &cache {
                    Some(c) => c.get_or_insert(&e.parsed, local),
                    None => local(),
                };
                facts::FileFacts {
                    id,
                    rel: e.parsed.input.rel.clone(),
                    local,
                    global: facts::global(config, registry, &index, id, &e.parsed),
                }
            })
            .collect();
        build(config, registry, options, per_file)
    }
}

/// The model of files, as [`Workspace::model`].
pub fn model(config: &Config, inputs: Vec<Input>, options: &ModelOptions) -> Model {
    Workspace::new(inputs).model(config, options)
}

/// Writes a model as JSON, pretty-printed, with a final line break.
pub fn render(model: &Model) -> String {
    // korsai-ignore[silent-error]: plain structs always serialize
    let mut out = serde_json::to_string_pretty(model).unwrap_or_default();
    out.push('\n');
    out
}

fn key_of(object: &kirigami_semantic::Object) -> ObjectKey {
    ObjectKey {
        object_type: object.object_type.clone(),
        name: object.name.clone(),
    }
}

fn build(
    config: &Config,
    registry: &kirigami_semantic::Registry,
    options: &ModelOptions,
    per_file: Vec<facts::FileFacts>,
) -> Model {
    let packages = packages::packages(
        &per_file,
        packages::full_folder_logic(&config.root),
        options.root_package.as_deref(),
    );
    let mut objects: BTreeMap<ObjectKey, ObjectFacts> = BTreeMap::new();
    let mut references = Vec::new();
    let mut security = Vec::new();
    let mut streams = Vec::new();
    let mut entry_procs: Vec<(ObjectKey, String, String)> = Vec::new();
    for f in per_file {
        let Some(oid) = registry.object_of(f.id) else {
            continue;
        };
        let object = registry.object(oid);
        // packages are listed in `packages`, not as objects
        if object.object_type == "DEVC" {
            continue;
        }
        let key = key_of(object);
        for (id, why) in &f.global.entry_procedures {
            entry_procs.push((key.clone(), id.clone(), why.clone()));
        }
        let o = objects.entry(key.clone()).or_insert_with(|| ObjectFacts {
            object_type: key.object_type.clone(),
            name: key.name.clone(),
            package: packages::package_of(&packages, &f.rel),
            files: Vec::new(),
            lines: Lines::default(),
            methods: 0,
            forms: 0,
            function_modules: 0,
            statements: 0,
            unknown_statements: 0,
            parse_errors: 0,
            entry_point: None,
            reachability: String::new(),
            procedures: Vec::new(),
            cds: None,
            dcl: None,
        });
        o.files.push(f.rel.clone());
        o.lines += f.local.lines;
        o.statements += f.local.statements;
        o.unknown_statements += f.local.unknown_statements;
        o.parse_errors += f.local.parse_errors;
        for p in &f.local.procedures {
            match p.kind.as_str() {
                "method" => o.methods += 1,
                "form" => o.forms += 1,
                _ => o.function_modules += 1,
            }
        }
        let mut procs = f.local.procedures.clone();
        for p in &mut procs {
            p.file = f.rel.clone();
            if let Some(params) = f.global.parameters.get(&p.id()) {
                p.metrics.parameters = Some(*params);
            }
        }
        o.procedures.extend(procs);
        if f.global.cds.is_some() {
            o.cds = f.global.cds;
        }
        if f.global.dcl.is_some() {
            o.dcl = f.global.dcl;
        }
        if o.entry_point.is_none() {
            o.entry_point = f.global.entry_point;
        }
        references.extend(f.global.references.into_iter().map(|mut r| {
            r.file = f.rel.clone();
            r
        }));
        security.extend(f.global.security.into_iter().map(|mut s| {
            s.file = f.rel.clone();
            s
        }));
        if let Some(stream) = f.local.stream {
            streams.push(statements::FileStatements {
                file: f.rel.clone(),
                statements: stream,
            });
        }
    }
    for o in objects.values_mut() {
        o.files.sort();
        o.procedures
            .sort_by(|a, b| (&a.file, a.line, &a.name).cmp(&(&b.file, b.line, &b.name)));
    }
    cds::link_access_control(&mut objects);
    references.sort();
    references.dedup();
    let catalog_report = options.catalog.as_ref().map(|c| {
        let mut report = c.annotate(&mut references);
        report.path = options.catalog_path.clone();
        report
    });
    let reachability = reach::compute(registry, &mut objects, &references, &entry_procs);
    streams.sort_by(|a, b| a.file.cmp(&b.file));

    let changed = options.changed.as_ref().map(|files| {
        let changed: BTreeSet<ObjectKey> = objects
            .values()
            .filter(|o| o.files.iter().any(|f| files.contains(f)))
            .map(|o| ObjectKey {
                object_type: o.object_type.clone(),
                name: o.name.clone(),
            })
            .collect();
        let dependents = reach::dependents(&references, &changed);
        Changed {
            since: options.changed_since.clone(),
            objects: changed.iter().cloned().collect(),
            dependents: dependents.iter().cloned().collect(),
        }
    });
    let mut objects: Vec<ObjectFacts> = objects.into_values().collect();
    if let Some(c) = &changed {
        let keep: BTreeSet<(&str, &str)> = c
            .objects
            .iter()
            .chain(&c.dependents)
            .map(|k| (k.object_type.as_str(), k.name.as_str()))
            .collect();
        objects.retain(|o| keep.contains(&(o.object_type.as_str(), o.name.as_str())));
        let files: BTreeSet<&String> = objects.iter().flat_map(|o| &o.files).collect();
        references.retain(|r| files.contains(&r.file));
        security.retain(|s| files.contains(&s.file));
        streams.retain(|s| files.contains(&s.file));
    }
    let mut security_facts = security::link(security, &references, &reachability.entry_points);
    if changed.is_some() {
        let kept: BTreeSet<(&str, &str)> = objects
            .iter()
            .map(|o| (o.object_type.as_str(), o.name.as_str()))
            .collect();
        security_facts
            .entry_points
            .retain(|e| kept.contains(&(e.object.object_type.as_str(), e.object.name.as_str())));
    }
    let mut totals = Totals {
        objects: objects.len() as u32,
        ..Totals::default()
    };
    for o in &objects {
        totals.files += o.files.len() as u32;
        totals.lines += o.lines;
        totals.statements += o.statements;
        totals.unknown_statements += o.unknown_statements;
        totals.parse_errors += o.parse_errors;
    }
    Model {
        version: MODEL_SCHEMA_VERSION,
        kirigami: crate::report::VERSION.to_string(),
        syntax_version: SyntaxVersion {
            version: config.settings.version.as_str().to_string(),
            source: if config.version_set {
                "config"
            } else {
                "default"
            }
            .to_string(),
            config: config
                .file
                .as_ref()
                .and_then(|f| f.file_name())
                .map(|f| f.to_string_lossy().into_owned()),
        },
        totals,
        packages,
        objects,
        references,
        reachability,
        security_facts,
        catalog: catalog_report,
        changed,
        statements: options.statements.then_some(streams),
    }
}
