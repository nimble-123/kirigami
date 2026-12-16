//! What a rule sees of a file, and what it reports.

use crate::flow::Procedure;
use crate::settings::Settings;
use crate::util::StreamItem;
use abap_syntax::{DecodeError, LineIndex, Severity, Span};
use kirigami_parser::{abap, cds};
use kirigami_semantic::typing::Typer;
use kirigami_semantic::{FileId, FileName, Registry};
use std::rc::Rc;

/// The parsed content of a file.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    Abap(&'a abap::Parse),
    Cds(&'a cds::Parse, cds::Dialect),
    /// Object metadata (`*.xml`); not parsed.
    Xml,
    /// The bytes are no valid UTF-8 text.
    Unreadable(&'a DecodeError),
}

/// A file of the run.
#[derive(Debug, Clone, Copy)]
pub struct File<'a> {
    pub id: FileId,
    /// The path as the engine reports it, with `/` as separator.
    pub path: &'a str,
    /// What the abapGit file name says, if it is one.
    pub name: Option<&'a FileName>,
    /// The normalized text (LF line breaks, no BOM); empty if unreadable.
    pub text: &'a str,
    pub lines: &'a LineIndex<'a>,
    pub source: Source<'a>,
    /// The bytes started with a UTF-8 byte order mark.
    pub bom: bool,
    /// The first line (from 0) that ended with a carriage return in the
    /// input.
    pub cr_line: Option<u32>,
}

/// A text change: replace `span` with `replacement`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextEdit {
    pub span: Span,
    pub replacement: String,
}

impl TextEdit {
    pub fn replace(span: Span, replacement: impl Into<String>) -> TextEdit {
        TextEdit {
            span,
            replacement: replacement.into(),
        }
    }

    pub fn insert(offset: u32, text: impl Into<String>) -> TextEdit {
        TextEdit::replace(Span::empty(offset), text)
    }

    pub fn delete(span: Span) -> TextEdit {
        TextEdit::replace(span, "")
    }
}

/// A fix for a finding: edits of the same file that do not overlap.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fix {
    /// What the fix does, for quickfix menus: "Replace EQ with =".
    pub title: String,
    pub edits: Vec<TextEdit>,
    /// Whether `kirigami fix` may apply it without review.
    pub safe: bool,
}

impl Fix {
    /// A safe fix.
    pub fn safe(title: impl Into<String>, edits: Vec<TextEdit>) -> Fix {
        Fix {
            title: title.into(),
            edits,
            safe: true,
        }
    }
}

/// What a rule reports: where, what, and optionally how to fix it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Finding {
    pub rule: &'static str,
    /// The file the finding is in, if not the checked one (for example the
    /// implementation of a class whose definition is checked).
    pub file: Option<FileId>,
    pub span: Span,
    pub message: String,
    pub fix: Option<Fix>,
    /// A severity chosen by the rule's options instead of the configured one.
    pub severity: Option<Severity>,
}

/// The context of a rule while it checks one file.
#[derive(Debug)]
pub struct Context<'a> {
    pub file: File<'a>,
    pub registry: &'a Registry,
    pub settings: &'a Settings,
    /// The generated objects the run does not check (`[skip_generated]`).
    pub skipped: Option<&'a std::collections::HashSet<kirigami_semantic::ObjectId>>,
    rule: &'static str,
    findings: Vec<Finding>,
    cache: Cache<'a>,
}

/// Analyses of the file that several rules share; built on first use.
#[derive(Default)]
struct Cache<'a> {
    procedures: std::cell::OnceCell<Rc<Vec<Procedure<'a>>>>,
    stream: std::cell::OnceCell<Rc<Vec<StreamItem>>>,
    typer: std::cell::OnceCell<Typer<'a>>,
}

impl std::fmt::Debug for Cache<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cache").finish_non_exhaustive()
    }
}

impl<'a> Context<'a> {
    pub fn new(file: File<'a>, registry: &'a Registry, settings: &'a Settings) -> Context<'a> {
        Context {
            file,
            registry,
            settings,
            skipped: None,
            rule: "",
            findings: Vec::new(),
            cache: Cache::default(),
        }
    }

    /// The data flow of the methods, forms and function modules of the
    /// file, built once for all rules.
    pub fn procedures(&self, file: &abap::ast::SourceFile) -> Rc<Vec<Procedure<'a>>> {
        let registry: &'a Registry = self.registry;
        let info = registry.info(self.file.id);
        self.cache
            .procedures
            .get_or_init(|| Rc::new(Procedure::all(file, info)))
            .clone()
    }

    /// The type resolver of the file, with its cache shared by all rules.
    pub fn typer(&self) -> &Typer<'a> {
        let settings: &'a Settings = self.settings;
        self.cache.typer.get_or_init(|| {
            Typer::new(self.registry, self.file.id, move |n: &str| {
                settings.error_namespace.contains(n)
            })
        })
    }

    /// The statements and comments of the file in abaplint's order
    /// ([`crate::util::statement_stream`]), built once for all rules.
    pub fn statement_stream(&self, file: &abap::ast::SourceFile) -> Rc<Vec<StreamItem>> {
        use abap::ast::AstNode as _;
        self.cache
            .stream
            .get_or_init(|| Rc::new(crate::util::statement_stream(file.syntax())))
            .clone()
    }

    /// Whether the run skips the object as generated.
    pub fn is_skipped(&self, object: kirigami_semantic::ObjectId) -> bool {
        self.skipped.is_some_and(|s| s.contains(&object))
    }

    /// Sets the rule whose findings follow; called by the engine.
    pub fn set_rule(&mut self, id: &'static str) {
        self.rule = id;
    }

    /// The text of the file.
    pub fn text(&self) -> &'a str {
        self.file.text
    }

    /// Reports a finding of the current rule.
    pub fn report(&mut self, span: Span, message: impl Into<String>) {
        self.push(span, message.into(), None);
    }

    /// Reports a finding with a fix.
    pub fn report_with_fix(&mut self, span: Span, message: impl Into<String>, fix: Fix) {
        self.push(span, message.into(), Some(fix));
    }

    /// Reports a finding of the current rule in another file of the run;
    /// `span` and the edits of `fix` refer to that file's text.
    pub fn report_in(
        &mut self,
        file: FileId,
        span: Span,
        message: impl Into<String>,
        fix: Option<Fix>,
    ) {
        if file == self.file.id {
            self.push(span, message.into(), fix);
            return;
        }
        self.findings.push(Finding {
            rule: self.rule,
            file: Some(file),
            span,
            message: message.into(),
            fix,
            severity: None,
        });
    }

    fn push(&mut self, span: Span, message: String, fix: Option<Fix>) {
        let len = self.file.text.len() as u32;
        let start = span.start.min(len);
        let span = Span::new(start, span.end.clamp(start, len));
        self.findings.push(Finding {
            rule: self.rule,
            file: None,
            span,
            message,
            fix,
            severity: None,
        });
    }

    /// Sets the severity of the last finding, for rules whose options choose
    /// the severity of some findings.
    pub fn set_last_severity(&mut self, severity: Severity) {
        if let Some(f) = self.findings.last_mut() {
            f.severity = Some(severity);
        }
    }

    /// The number of findings reported so far.
    pub fn len(&self) -> usize {
        self.findings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }

    /// Drops the findings from `len` on; the engine uses it when a rule
    /// fails half-way.
    pub fn truncate(&mut self, len: usize) {
        self.findings.truncate(len);
    }

    /// The findings, in the order they were reported.
    pub fn into_findings(self) -> Vec<Finding> {
        self.findings
    }
}
