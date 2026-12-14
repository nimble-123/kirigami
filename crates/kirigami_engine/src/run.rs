//! A lint run: parse, build the registry, run the rules, filter and sort.

use crate::config::{ActiveRule, Config};
use crate::suppress;
use abap_syntax::{DecodeError, LineIndex, Position, Severity, SourceText, Span};
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::{abap, cds};
use kirigami_rules::{Context, File, Finding, Fix, Rule, Source};
use kirigami_semantic::{FileInfo, FileName, Language, Registry, RegistryBuilder, abapgit};
use rayon::prelude::*;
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

enum Tree {
    Abap(abap::Parse),
    Cds(cds::Parse, cds::Dialect),
    Xml,
}

struct Parsed {
    input: Input,
    name: Option<FileName>,
    text: SourceText,
    error: Option<DecodeError>,
    tree: Tree,
}

fn parse(input: Input) -> Parsed {
    let name = abapgit::classify(&input.path);
    let language = name.as_ref().map_or(Language::Abap, |n| n.language);
    let (text, error) = match SourceText::decode(&input.bytes) {
        Ok(t) => (t, None),
        Err(e) => (SourceText::from_normalized(String::new()), Some(e)),
    };
    let tree = match language {
        Language::Abap => Tree::Abap(abap::parse(&text)),
        Language::FlowLogic => Tree::Abap(abap::parse_with(&text, abap::Mode::FlowLogic)),
        Language::Cds(d) => Tree::Cds(cds::parse(&text, d), d),
        Language::Xml => Tree::Xml,
    };
    Parsed {
        input,
        name,
        text,
        error,
        tree,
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
        Language::Xml => 0,
    }
}

/// Checks files with the configuration. Never fails: problems in a file are
/// findings, and a rule that fails yields an `internal_error` finding.
pub fn check(config: &Config, mut inputs: Vec<Input>) -> Report {
    inputs.sort_by(|a, b| (a.dependency, &a.path).cmp(&(b.dependency, &b.path)));
    inputs.dedup_by(|a, b| a.path == b.path && a.dependency == b.dependency);
    let parsed: Vec<Parsed> = inputs.into_par_iter().map(parse).collect();

    let infos: Vec<FileInfo> = parsed
        .par_iter()
        .map(|p| match (&p.error, &p.tree) {
            (None, Tree::Abap(parse)) => FileInfo::of_abap(&parse.source_file()),
            (None, Tree::Xml) => FileInfo::of_xml(p.text.text()),
            _ => FileInfo::default(),
        })
        .collect();
    let mut builder = RegistryBuilder::default();
    for ((id, p), info) in parsed.iter().enumerate().zip(infos) {
        if let Some(name) = &p.name {
            builder.add_with_info(id, name.clone(), p.input.dependency, info);
        }
    }
    let registry = builder.build();
    let dispatch = Dispatch::new(&config.rules);

    let per_file: Vec<Checked> = parsed
        .par_iter()
        .enumerate()
        .filter(|(_, p)| !p.input.dependency)
        .map(|(id, p)| check_file(config, &dispatch, &registry, id, p))
        .collect();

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
    // in the implementation part of a class; files of dependencies have none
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
            severity: severity_of(&config.rules, finding.rule),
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

fn check_file(
    config: &Config,
    dispatch: &Dispatch,
    registry: &Registry,
    id: usize,
    p: &Parsed,
) -> Checked {
    let text = p.text.text();
    let lines = LineIndex::new(text);
    let source = match (&p.error, &p.tree) {
        (Some(e), _) => Source::Unreadable(e),
        (None, Tree::Abap(parse)) => Source::Abap(parse),
        (None, Tree::Cds(parse, d)) => Source::Cds(parse, *d),
        (None, Tree::Xml) => Source::Xml,
    };
    let file = File {
        id,
        path: &p.input.path,
        name: p.name.as_ref(),
        text,
        lines: &lines,
        source,
    };
    let rules = &config.rules;
    let mut runner = Runner {
        rules,
        skip: rules.iter().map(|r| r.excludes(&p.input.rel)).collect(),
        failed: Vec::new(),
        cx: Context::new(file, registry, &config.settings),
    };

    for &i in &dispatch.files {
        runner.run(i, |r, cx| r.check_file(cx));
    }
    match source {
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
    let (foreign, mut findings): (Vec<Finding>, Vec<Finding>) = runner
        .cx
        .into_findings()
        .into_iter()
        .partition(|f| f.file.is_some());
    let foreign = foreign
        .into_iter()
        .filter_map(|f| f.file.map(|target| (target, f)))
        .collect();
    if let Source::Abap(parse) = source {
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
        });
    }

    let diagnostics = findings
        .into_iter()
        .map(|f| {
            let severity = severity_of(rules, f.rule);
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
