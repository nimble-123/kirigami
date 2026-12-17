//! A lint run: parse, build the registry, run the rules, filter and sort.

use crate::config::{ActiveRule, Config};
use crate::suppress;
use abap_syntax::{DecodeError, LineIndex, Position, Severity, SourceText, Span};
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::{abap, cds};
use kirigami_rules::{Context, File, Finding, Fix, Rule, Source};
use kirigami_semantic::{FileInfo, FileName, Language, Registry, RegistryBuilder, abapgit};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The ID of findings for rules that failed internally.
pub const INTERNAL_ERROR: &str = "internal_error";

/// A file to check, or a file of a dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// The path as it is reported.
    pub path: String,
    /// The path relative to the configuration root, with `/`, for
    /// exclusion patterns.
    pub rel: String,
    pub bytes: Vec<u8>,
    /// Files of dependencies are only read for knowledge, not checked.
    pub dependency: bool,
}

impl Input {
    /// A file of the project whose reported path is also relative to the
    /// root.
    pub fn new(path: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Input {
        let path = path.into();
        Input {
            rel: path.replace('\\', "/"),
            path,
            bytes: bytes.into(),
            dependency: false,
        }
    }
}

/// A finding as the engine reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub rule: &'static str,
    pub severity: Severity,
    /// Index into [`Report::files`].
    pub file: usize,
    pub span: Span,
    pub start: Position,
    pub end: Position,
    pub message: String,
    pub fix: Option<Fix>,
}

/// A checked file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportFile {
    pub path: String,
    pub rel: String,
    /// The normalized text; empty for unreadable files.
    pub text: String,
}

/// The result of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The checked files, sorted by path; dependencies are not listed.
    pub files: Vec<ReportFile>,
    /// Sorted by file, position and rule ID.
    pub diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// The number of diagnostics with the given severity.
    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    }

    /// The highest severity of all diagnostics.
    pub fn max_severity(&self) -> Option<Severity> {
        self.diagnostics.iter().map(|d| d.severity).max()
    }
}

pub(crate) enum Tree {
    Abap(abap::Parse),
    Cds(cds::Parse, cds::Dialect),
    Xml,
}

pub(crate) struct Parsed {
    pub(crate) input: Input,
    pub(crate) name: Option<FileName>,
    pub(crate) text: SourceText,
    pub(crate) error: Option<DecodeError>,
    pub(crate) tree: Tree,
    /// The source with its macro calls expanded, if it has any; the rules
    /// and the registry see this one (see [`abap::macros`]).
    pub(crate) expanded: Option<Expanded>,
}

pub(crate) struct Expanded {
    pub(crate) expansion: abap::macros::Expansion,
    pub(crate) text: SourceText,
    pub(crate) parse: abap::Parse,
}

impl Parsed {
    /// The text and ABAP tree the rules check.
    pub(crate) fn checked(&self) -> (&SourceText, Option<&abap::Parse>) {
        match (&self.expanded, &self.tree) {
            (Some(e), _) => (&e.text, Some(&e.parse)),
            (None, Tree::Abap(p)) => (&self.text, Some(p)),
            (None, _) => (&self.text, None),
        }
    }
}

/// Parses a file that may call `macros` defined in other files of its
/// program (name in lower case, body statements).
fn parse_with_macros(input: Input, macros: &HashMap<String, Vec<String>>) -> Parsed {
    let name = abapgit::classify(&input.path);
    let language = name.as_ref().map_or(Language::Abap, |n| n.language);
    let (text, error) = match SourceText::decode(&input.bytes) {
        Ok(t) => (t, None),
        Err(e) => (SourceText::from_normalized(String::new()), Some(e)),
    };
    let tree = match language {
        Language::Abap if !macros.is_empty() => {
            let names: HashSet<String> = macros.keys().cloned().collect();
            Tree::Abap(abap::parse_with_macros(&text, &names))
        }
        Language::Abap => Tree::Abap(abap::parse(&text)),
        Language::FlowLogic => Tree::Abap(abap::parse_with(&text, abap::Mode::FlowLogic)),
        Language::Cds(d) => Tree::Cds(cds::parse(&text, d), d),
        Language::Xml | Language::Json => Tree::Xml,
    };
    let expanded = match (&tree, language) {
        (Tree::Abap(parse), Language::Abap) if error.is_none() => {
            abap::macros::expand_with(text.text(), parse, macros).map(|expansion| {
                let text = SourceText::from_normalized(expansion.text().to_string());
                let parse = if macros.is_empty() {
                    abap::parse(&text)
                } else {
                    let names: HashSet<String> = macros.keys().cloned().collect();
                    abap::parse_with_macros(&text, &names)
                };
                Expanded {
                    expansion,
                    text,
                    parse,
                }
            })
        }
        _ => None,
    };
    Parsed {
        input,
        name,
        text,
        error,
        tree,
        expanded,
    }
}

/// The number of syntax errors in a source, parsed as the file at `path`
/// would be; for `fix`, which must not make a file worse.
pub(crate) fn syntax_errors(path: &str, text: &SourceText) -> usize {
    let language = abapgit::classify(path).map_or(Language::Abap, |n| n.language);
    match language {
        Language::Abap => abap::parse(text).errors().len(),
        Language::FlowLogic => abap::parse_with(text, abap::Mode::FlowLogic).errors().len(),
        Language::Cds(d) => cds::parse(text, d).errors().len(),
        Language::Xml | Language::Json => 0,
    }
}

/// A parsed file with what it declares.
pub(crate) struct Entry {
    pub(crate) parsed: Parsed,
    pub(crate) info: FileInfo,
}

fn entry(input: Input) -> Entry {
    entry_with_macros(input, &HashMap::new())
}

fn entry_with_macros(input: Input, macros: &HashMap<String, Vec<String>>) -> Entry {
    let parsed = parse_with_macros(input, macros);
    let info = match (&parsed.error, &parsed.tree) {
        (None, Tree::Abap(_)) => {
            let parse = parsed.checked().1.expect("ABAP is parsed");
            FileInfo {
                syntax_errors: !parse.errors().is_empty(),
                ..FileInfo::of_abap(&parse.source_file())
            }
        }
        (None, Tree::Xml)
            if parsed
                .name
                .as_ref()
                .is_some_and(|n| n.language == Language::Json) =>
        {
            FileInfo::default()
        }
        (None, Tree::Xml) => FileInfo::of_xml(parsed.text.text()),
        (None, Tree::Cds(parse, cds::Dialect::Ddls)) => {
            let mut info = FileInfo::of_cds(&parse.source_file());
            if !parse.errors().is_empty() {
                info.cds = None;
            }
            info
        }
        _ => FileInfo::default(),
    };
    Entry { parsed, info }
}

/// Parsed files that stay in memory between runs, for the editor: an
/// update parses only the changed file (ARCHITECTURE 6.2).
#[derive(Default)]
pub struct Workspace {
    /// Sorted by (dependency, path), unique.
    pub(crate) entries: Vec<Entry>,
    /// The registry of all entries, by index; kept up to date by `update`
    /// and `remove`.
    pub(crate) registry: Registry,
}

impl std::fmt::Debug for Workspace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workspace")
            .field("files", &self.entries.len())
            .finish()
    }
}

fn key(input: &Input) -> (bool, &str) {
    (input.dependency, input.path.as_str())
}

impl Workspace {
    /// Parses the inputs in parallel.
    pub fn new(mut inputs: Vec<Input>) -> Workspace {
        inputs.sort_by(|a, b| key(a).cmp(&key(b)));
        inputs.dedup_by(|a, b| key(a) == key(b));
        let mut w = Workspace {
            entries: inputs.into_par_iter().map(entry).collect(),
            registry: Registry::default(),
        };
        w.rebuild();
        w.resolve_include_macros(None);
        w
    }

    /// Parses again the files with syntax errors that call macros defined
    /// in other files of their program, such as the `TOP` include of a
    /// function group (abaplint knows macros through the includes). With
    /// `only`, just that entry.
    fn resolve_include_macros(&mut self, only: Option<usize>) {
        let has_errors = |e: &Entry| {
            !e.parsed.input.dependency
                && matches!(&e.parsed.tree, Tree::Abap(p) if !p.errors().is_empty())
                && e.parsed
                    .name
                    .as_ref()
                    .is_some_and(|n| n.language == Language::Abap)
        };
        let candidates: Vec<usize> = match only {
            Some(i) => vec![i]
                .into_iter()
                .filter(|i| has_errors(&self.entries[*i]))
                .collect(),
            None => (0..self.entries.len())
                .filter(|i| has_errors(&self.entries[*i]))
                .collect(),
        };
        if candidates.is_empty() {
            return;
        }
        let defines = |e: &Entry| match &e.parsed.tree {
            Tree::Abap(p) => abap::macros::definitions(p),
            _ => Vec::new(),
        };
        let graph = kirigami_semantic::includes::IncludeGraph::build(&self.registry);
        let registry = &self.registry;
        let replaced: Vec<(usize, Entry)> = candidates
            .into_par_iter()
            .filter_map(|id| {
                let mut family = graph.program_files(id);
                if let Some(o) = registry.object_of(id)
                    && registry.object(o).object_type == "FUGR"
                {
                    family.extend(registry.object(o).files.iter().copied());
                }
                // includes named directly, also without metadata
                for inc in &registry.info(id).includes {
                    if let Some(o) = registry.find("PROG", &inc.name) {
                        family.extend(registry.object(o).files.iter().copied());
                    }
                }
                family.sort_unstable();
                family.dedup();
                let mut macros: HashMap<String, Vec<String>> = HashMap::new();
                for f in family.into_iter().filter(|f| *f != id) {
                    for (name, body) in self.entries.get(f).map(defines).unwrap_or_default() {
                        macros.entry(name).or_insert(body);
                    }
                }
                if macros.is_empty() {
                    return None;
                }
                let old = &self.entries[id];
                let errors = |e: &Entry| match &e.parsed.tree {
                    Tree::Abap(p) => p.errors().len(),
                    _ => 0,
                };
                let again = entry_with_macros(old.parsed.input.clone(), &macros);
                (errors(&again) < errors(old)).then_some((id, again))
            })
            .collect();
        for (id, e) in replaced {
            self.registry.set_info(id, e.info.clone());
            self.entries[id] = e;
        }
    }

    fn rebuild(&mut self) {
        let mut builder = RegistryBuilder::default();
        for (id, e) in self.entries.iter().enumerate() {
            if let Some(name) = &e.parsed.name {
                builder.add_with_info(id, name.clone(), e.parsed.input.dependency, e.info.clone());
            }
        }
        self.registry = builder.build();
    }

    /// Adds or replaces a file. Replacing a file keeps the registry and
    /// changes only what the file declares, the editor case.
    pub fn update(&mut self, input: Input) {
        let e = entry(input);
        match self
            .entries
            .binary_search_by(|x| key(&x.parsed.input).cmp(&key(&e.parsed.input)))
        {
            Ok(i) => {
                self.registry.set_info(i, e.info.clone());
                self.entries[i] = e;
                self.resolve_include_macros(Some(i));
            }
            Err(i) => {
                self.entries.insert(i, e);
                self.rebuild();
                self.resolve_include_macros(Some(i));
            }
        }
    }

    /// Removes a file of the project.
    pub fn remove(&mut self, path: &str) {
        let before = self.entries.len();
        self.entries
            .retain(|e| e.parsed.input.dependency || e.parsed.input.path != path);
        if self.entries.len() != before {
            self.rebuild();
        }
    }

    /// The file of the project with this path.
    pub fn get(&self, path: &str) -> Option<&Input> {
        self.entries
            .iter()
            .map(|e| &e.parsed.input)
            .find(|i| !i.dependency && i.path == path)
    }

    /// The paths of the project's files of the same abapGit object as
    /// `path` (the file itself included), sorted.
    pub fn object_files(&self, path: &str) -> Vec<String> {
        let name = abapgit::classify(path);
        self.entries
            .iter()
            .map(|e| &e.parsed)
            .filter(|p| !p.input.dependency)
            .filter(|p| {
                p.input.path == path
                    || match (&p.name, &name) {
                        (Some(a), Some(b)) => {
                            a.object_type == b.object_type && a.object_name == b.object_name
                        }
                        _ => false,
                    }
            })
            .map(|p| p.input.path.clone())
            .collect()
    }

    /// Checks all files of the project, or only those named in `only`;
    /// the registry always knows every file.
    pub fn check(&self, config: &Config, only: Option<&[String]>) -> Report {
        let registry = &self.registry;
        let dispatch = Dispatch::new(&config.rules);
        let skipped = crate::generated::skipped(registry, config.skip_generated);
        let wanted = |id: usize, p: &Parsed| {
            !p.input.dependency
                && !config.reports_nothing(&p.input.rel)
                && only.is_none_or(|o| o.contains(&p.input.path))
                && registry.object_of(id).is_none_or(|o| !skipped.contains(&o))
        };
        let mut per_file: Vec<Checked> = self
            .entries
            .par_iter()
            .enumerate()
            .filter(|(id, e)| wanted(*id, &e.parsed))
            .map(|(id, e)| check_file(config, &dispatch, registry, &skipped, id, &e.parsed))
            .collect();
        for checked in &mut per_file {
            checked.foreign = std::mem::take(&mut checked.foreign)
                .into_iter()
                .filter_map(|(target, f)| match &self.entries[target].parsed.expanded {
                    Some(e) => from_expansion(f, &e.expansion).map(|f| (target, f)),
                    None => Some((target, f)),
                })
                .collect();
        }
        assemble(config, per_file)
    }
}

/// Checks files with the configuration. Never fails: problems in a file are
/// findings, and a rule that fails yields an `internal_error` finding.
pub fn check(config: &Config, inputs: Vec<Input>) -> Report {
    Workspace::new(inputs).check(config, None)
}

fn assemble(config: &Config, per_file: Vec<Checked>) -> Report {
    let mut report = Report::default();
    let mut index_of = std::collections::HashMap::new();
    let mut foreign = Vec::new();
    for (index, checked) in per_file.into_iter().enumerate() {
        let mut diagnostics = checked.diagnostics;
        for d in &mut diagnostics {
            d.file = index;
        }
        index_of.insert(checked.id, index);
        report.files.push(checked.file);
        report.diagnostics.extend(diagnostics);
        foreign.extend(checked.foreign);
    }
    // findings in other files than the checked one, such as a missing method
    // in the implementation part of a class; files of dependencies and files
    // that are not checked have none
    for (target, finding) in foreign {
        let Some(&index) = index_of.get(&target) else {
            continue;
        };
        let text = &report.files[index].text;
        let lines = LineIndex::new(text);
        let len = text.len() as u32;
        let start = finding.span.start.min(len);
        let span = Span::new(start, finding.span.end.clamp(start, len));
        report.diagnostics.push(Diagnostic {
            rule: finding.rule,
            severity: finding
                .severity
                .unwrap_or_else(|| severity_of(&config.rules, finding.rule)),
            file: index,
            span,
            start: lines.position(span.start),
            end: lines.position(span.end),
            message: finding.message,
            fix: finding.fix,
        });
    }
    report.diagnostics.sort_by(|a, b| {
        (a.file, a.span.start, a.rule, &a.message, a.span.end).cmp(&(
            b.file,
            b.span.start,
            b.rule,
            &b.message,
            b.span.end,
        ))
    });
    report
}

/// Which rules want what, by index into the configured rules.
struct Dispatch {
    nodes: Vec<Vec<usize>>,
    statements: Vec<usize>,
    abap: Vec<usize>,
    cds: Vec<usize>,
    files: Vec<usize>,
}

impl Dispatch {
    fn new(rules: &[ActiveRule]) -> Dispatch {
        let mut d = Dispatch {
            nodes: vec![Vec::new(); abap::SyntaxKind::ALL.len()],
            statements: Vec::new(),
            abap: Vec::new(),
            cds: Vec::new(),
            files: Vec::new(),
        };
        for (i, r) in rules.iter().enumerate() {
            let interests = r.rule.interests();
            for k in interests.nodes {
                d.nodes[*k as usize].push(i);
            }
            if interests.statements {
                d.statements.push(i);
            }
            if interests.abap {
                d.abap.push(i);
            }
            if interests.cds {
                d.cds.push(i);
            }
            if interests.files {
                d.files.push(i);
            }
        }
        d
    }

    fn walks(&self) -> bool {
        !self.statements.is_empty() || self.nodes.iter().any(|n| !n.is_empty())
    }
}

/// Runs one rule call; a panic disables the rule for the file and becomes
/// an `internal_error` finding.
struct Runner<'r, 'a> {
    rules: &'r [ActiveRule],
    skip: Vec<bool>,
    failed: Vec<(usize, String)>,
    cx: Context<'a>,
}

impl Runner<'_, '_> {
    fn run(&mut self, i: usize, f: impl FnOnce(&dyn Rule, &mut Context<'_>)) {
        if self.skip[i] {
            return;
        }
        let rule = &self.rules[i];
        self.cx.set_rule(rule.entry.meta.id);
        let before = self.cx.len();
        let cx = &mut self.cx;
        let result = catch_unwind(AssertUnwindSafe(|| f(rule.rule.as_ref(), cx)));
        if let Err(payload) = result {
            self.cx.truncate(before);
            self.skip[i] = true;
            let why = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown cause".into());
            self.failed.push((i, why));
        }
    }
}

fn severity_of(rules: &[ActiveRule], id: &str) -> Severity {
    rules
        .iter()
        .find(|r| r.entry.meta.id == id)
        .map_or(Severity::Error, |r| r.severity)
}

struct Checked {
    id: usize,
    file: ReportFile,
    diagnostics: Vec<Diagnostic>,
    foreign: Vec<(usize, Finding)>,
}

/// Whether the ABAP of a file is checked: that of classes, interfaces,
/// programs, function groups and type pools, and of files without an abapGit
/// name.
pub(crate) fn is_abap_object(name: Option<&kirigami_semantic::FileName>) -> bool {
    name.is_none_or(|n| {
        matches!(
            n.object_type.as_str(),
            "CLAS" | "INTF" | "PROG" | "FUGR" | "TYPE"
        )
    })
}

fn check_file(
    config: &Config,
    dispatch: &Dispatch,
    registry: &Registry,
    skipped: &std::collections::HashSet<kirigami_semantic::ObjectId>,
    id: usize,
    p: &Parsed,
) -> Checked {
    let rules = &config.rules;
    let excluded: Vec<bool> = rules.iter().map(|r| r.excludes(&p.input.rel)).collect();
    let (mut findings, mut failed) = match &p.expanded {
        None => run_rules(config, dispatch, registry, skipped, id, p, false, &excluded),
        Some(e) => {
            // rules of the layout see the source, the others its expansion
            let layout: Vec<bool> = rules.iter().map(|r| r.entry.meta.checks_layout()).collect();
            let skip = |want: bool| -> Vec<bool> {
                excluded
                    .iter()
                    .zip(&layout)
                    .map(|(x, l)| *x || *l != want)
                    .collect()
            };
            let (mut findings, mut failed) = run_rules(
                config,
                dispatch,
                registry,
                skipped,
                id,
                p,
                false,
                &skip(true),
            );
            let (more, more_failed) = run_rules(
                config,
                dispatch,
                registry,
                skipped,
                id,
                p,
                true,
                &skip(false),
            );
            findings.extend(more.into_iter().filter_map(|f| match f.file {
                Some(_) => Some(f),
                None => from_expansion(f, &e.expansion),
            }));
            failed.extend(more_failed);
            (findings, failed)
        }
    };
    failed.sort();
    let (foreign, local): (Vec<Finding>, Vec<Finding>) = std::mem::take(&mut findings)
        .into_iter()
        .partition(|f| f.file.is_some());
    findings = local;
    let foreign = foreign
        .into_iter()
        .filter_map(|f| f.file.map(|target| (target, f)))
        .collect();
    let text = p.text.text();
    let lines = LineIndex::new(text);
    if let (None, Tree::Abap(parse)) = (&p.error, &p.tree) {
        findings.retain(|f| {
            let meta = rules
                .iter()
                .find(|r| r.entry.meta.id == f.rule)
                .map(|r| r.entry.meta);
            !meta.is_some_and(|m| suppress::suppressed(f, m, parse))
        });
    }
    for (i, why) in failed {
        findings.push(Finding {
            rule: INTERNAL_ERROR,
            file: None,
            span: Span::empty(0),
            message: format!(
                "rule `{}` failed on this file and was skipped: {why}",
                rules[i].entry.meta.id
            ),
            fix: None,
            severity: None,
        });
    }

    let diagnostics = findings
        .into_iter()
        .map(|f| {
            let severity = f.severity.unwrap_or_else(|| severity_of(rules, f.rule));
            Diagnostic {
                rule: f.rule,
                severity,
                file: 0,
                span: f.span,
                start: lines.position(f.span.start),
                end: lines.position(f.span.end),
                message: f.message,
                fix: f.fix,
            }
        })
        .collect();
    let file = ReportFile {
        path: p.input.path.clone(),
        rel: p.input.rel.clone(),
        text: text.to_string(),
    };
    Checked {
        id,
        file,
        diagnostics,
        foreign,
    }
}

/// Runs the rules not in `skip` on a file, on its source or (with
/// `expanded`) on its source with the macro calls expanded; the findings
/// and the rules that failed.
#[allow(clippy::too_many_arguments)]
fn run_rules(
    config: &Config,
    dispatch: &Dispatch,
    registry: &Registry,
    skipped: &std::collections::HashSet<kirigami_semantic::ObjectId>,
    id: usize,
    p: &Parsed,
    expanded: bool,
    skip: &[bool],
) -> (Vec<Finding>, Vec<(usize, String)>) {
    let (text, parse) = match (&p.expanded, expanded) {
        (Some(e), true) => (&e.text, Some(&e.parse)),
        _ => (
            &p.text,
            match &p.tree {
                Tree::Abap(parse) => Some(parse),
                _ => None,
            },
        ),
    };
    let text = text.text();
    let lines = LineIndex::new(text);
    let source = match (&p.error, &p.tree, parse) {
        (Some(e), _, _) => Source::Unreadable(e),
        (None, Tree::Abap(_), Some(parse)) => Source::Abap(parse),
        (None, Tree::Cds(parse, d), _) => Source::Cds(parse, *d),
        (None, _, _) => Source::Xml,
    };
    let file = File {
        id,
        path: &p.input.path,
        name: p.name.as_ref(),
        text,
        lines: &lines,
        source,
        bom: p.text.has_bom(),
        cr_line: p.text.cr_line(),
    };
    let rules = &config.rules;
    let mut runner = Runner {
        rules,
        skip: skip.to_vec(),
        failed: Vec::new(),
        cx: {
            let mut cx = Context::new(file, registry, &config.settings);
            cx.skipped = Some(skipped);
            cx
        },
    };

    for &i in &dispatch.files {
        runner.run(i, |r, cx| r.check_file(cx));
    }
    match source {
        // abaplint checks the ABAP of classes, interfaces, programs, function
        // groups and type pools; other objects (Web Dynpro, …) are left out
        Source::Abap(_) if !is_abap_object(p.name.as_ref()) => {}
        Source::Abap(parse) => {
            let root = parse.source_file();
            for &i in &dispatch.abap {
                runner.run(i, |r, cx| r.check_abap(&root, cx));
            }
            if dispatch.walks() {
                for node in parse.syntax().descendants() {
                    let kind = node.kind();
                    for &i in &dispatch.nodes[kind as usize] {
                        runner.run(i, |r, cx| r.check_node(&node, cx));
                    }
                    if kind.is_statement()
                        && !dispatch.statements.is_empty()
                        && let Some(stmt) = Statement::cast(node.clone())
                    {
                        for &i in &dispatch.statements {
                            runner.run(i, |r, cx| r.check_statement(&stmt, cx));
                        }
                    }
                }
            }
        }
        Source::Cds(parse, _) => {
            let root = parse.source_file();
            for &i in &dispatch.cds {
                runner.run(i, |r, cx| r.check_cds(&root, cx));
            }
        }
        Source::Xml | Source::Unreadable(_) => {}
    }
    let failed = std::mem::take(&mut runner.failed);
    (runner.cx.into_findings(), failed)
}

/// Maps a finding in the expanded text of a file back to its source. A
/// finding in the expansion of a macro call is reported at the call, as
/// abaplint does, without a fix; a fix that changes an expansion is
/// dropped.
fn from_expansion(mut f: Finding, e: &abap::macros::Expansion) -> Option<Finding> {
    let (span, in_macro) = e.map_span(f.span);
    if in_macro {
        f.fix = None;
    } else if let Some(fix) = &mut f.fix {
        if fix.edits.iter().any(|t| e.touches(t.span)) {
            f.fix = None;
        } else {
            for t in &mut fix.edits {
                t.span = e.map_span(t.span).0;
            }
        }
    }
    f.span = span;
    Some(f)
}
