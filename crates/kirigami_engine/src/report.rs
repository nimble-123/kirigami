//! Reporters: how a [`Report`] is written (FR-30, FR-31).

use crate::config::Config;
use crate::run::{Diagnostic, Report};
use abap_syntax::Severity;
use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet};
use serde_json::{Value, json};
use std::fmt::Write as _;

/// The version of kirigami, written into JSON and SARIF.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version of the JSON schema of [`Format::Json`].
pub const JSON_SCHEMA_VERSION: u32 = 1;

/// An output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// Code excerpt with marker, like rustc and clippy.
    Pretty,
    /// One line per finding: `file:line:column: severity rule message`.
    Compact,
    Json,
    /// SARIF 2.1.0 for code scanning.
    Sarif,
}

impl Format {
    pub const ALL: &'static [Format] =
        &[Format::Pretty, Format::Compact, Format::Json, Format::Sarif];

    pub fn as_str(self) -> &'static str {
        match self {
            Format::Pretty => "pretty",
            Format::Compact => "compact",
            Format::Json => "json",
            Format::Sarif => "sarif",
        }
    }
}

/// Writes a report in a format; `color` only affects [`Format::Pretty`].
pub fn render(format: Format, report: &Report, config: &Config, color: bool) -> String {
    match format {
        Format::Pretty => pretty(report, color),
        Format::Compact => compact(report),
        Format::Json => json_report(report),
        Format::Sarif => sarif(report, config),
    }
}

fn level(severity: Severity) -> Level<'static> {
    match severity {
        Severity::Error => Level::ERROR,
        Severity::Warning => Level::WARNING,
        Severity::Info => Level::INFO,
    }
}

/// A short summary: `2 errors, 1 warning in 14 files`.
pub fn summary(report: &Report) -> String {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("{n} {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let mut parts = vec![
        plural(report.count(Severity::Error), "error", "errors"),
        plural(report.count(Severity::Warning), "warning", "warnings"),
    ];
    let infos = report.count(Severity::Info);
    if infos > 0 {
        parts.push(plural(infos, "info", "infos"));
    }
    format!(
        "{} in {}",
        parts.join(", "),
        plural(report.files.len(), "file", "files")
    )
}

fn pretty(report: &Report, color: bool) -> String {
    let renderer = if color {
        Renderer::styled()
    } else {
        Renderer::plain()
    };
    let mut out = String::new();
    for d in &report.diagnostics {
        let file = &report.files[d.file];
        let text = file.text.as_str();
        let mut range = d.span.start as usize..d.span.end as usize;
        if range.is_empty() {
            // mark one character so that the marker is visible
            let next = text[range.start..]
                .chars()
                .next()
                .filter(|c| *c != '\n')
                .map_or(0, char::len_utf8);
            range.end = range.start + next;
        }
        let title = level(d.severity)
            .primary_title(d.message.as_str())
            .id(d.rule);
        let mut groups = vec![
            title.element(
                Snippet::source(text)
                    .path(file.path.as_str())
                    .fold(true)
                    .annotation(AnnotationKind::Primary.span(range)),
            ),
        ];
        if let Some(fix) = &d.fix {
            groups.push(Group::with_title(
                Level::HELP.secondary_title(format!("fix available: {}", fix.title)),
            ));
        }
        out.push_str(&renderer.render(&groups));
        out.push_str("\n\n");
    }
    out.push_str(&summary(report));
    out.push('\n');
    out
}

fn compact(report: &Report) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        let _ = writeln!(
            out,
            "{}:{}:{}: {} {} {}",
            report.files[d.file].path, d.start.line, d.start.column, d.severity, d.rule, d.message
        );
    }
    out
}

fn position(p: &abap_syntax::Position) -> Value {
    json!({ "line": p.line, "column": p.column, "offset": p.offset })
}

fn diagnostic_json(report: &Report, d: &Diagnostic) -> Value {
    let file = &report.files[d.file];
    let fix = d.fix.as_ref().map(|f| {
        let lines = abap_syntax::LineIndex::new(&file.text);
        json!({
            "title": f.title,
            "safe": f.safe,
            "edits": f.edits.iter().map(|e| json!({
                "range": {
                    "start": position(&lines.position(e.span.start)),
                    "end": position(&lines.position(e.span.end)),
                },
                "replacement": e.replacement,
            })).collect::<Vec<_>>(),
        })
    });
    json!({
        "rule": d.rule,
        "severity": d.severity.as_str(),
        "path": file.path,
        "message": d.message,
        "range": { "start": position(&d.start), "end": position(&d.end) },
        "fix": fix,
    })
}

fn json_report(report: &Report) -> String {
    let value = json!({
        "version": JSON_SCHEMA_VERSION,
        "tool": { "name": "kirigami", "version": VERSION },
        "summary": {
            "files": report.files.len(),
            "errors": report.count(Severity::Error),
            "warnings": report.count(Severity::Warning),
            "infos": report.count(Severity::Info),
        },
        "diagnostics": report.diagnostics.iter().map(|d| diagnostic_json(report, d)).collect::<Vec<_>>(),
    });
    let mut s = serde_json::to_string_pretty(&value).unwrap_or_default();
    s.push('\n');
    s
}

fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

fn sarif(report: &Report, config: &Config) -> String {
    let mut ids: Vec<&'static str> = config.rules.iter().map(|r| r.entry.meta.id).collect();
    for d in &report.diagnostics {
        if !ids.contains(&d.rule) {
            ids.push(d.rule);
        }
    }
    let rules: Vec<Value> = ids
        .iter()
        .map(|id| match config.rule(id) {
            Some(r) => json!({
                "id": id,
                "name": r.entry.meta.title,
                "shortDescription": { "text": r.entry.meta.title },
                "fullDescription": { "text": r.entry.meta.description },
                "defaultConfiguration": { "level": sarif_level(r.severity) },
                "properties": { "group": r.entry.meta.group.as_str() },
            }),
            None => json!({
                "id": id,
                "shortDescription": { "text": "Internal error of a rule" },
                "defaultConfiguration": { "level": "error" },
            }),
        })
        .collect();
    let results: Vec<Value> = report
        .diagnostics
        .iter()
        .map(|d| {
            let file = &report.files[d.file];
            let region = |s: &abap_syntax::Position, e: &abap_syntax::Position| {
                json!({
                    "startLine": s.line,
                    "startColumn": s.column,
                    "endLine": e.line,
                    "endColumn": e.column,
                })
            };
            let mut result = json!({
                "ruleId": d.rule,
                "ruleIndex": ids.iter().position(|id| *id == d.rule).unwrap_or(0),
                "level": sarif_level(d.severity),
                "message": { "text": d.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": file.rel, "uriBaseId": "%SRCROOT%" },
                        "region": region(&d.start, &d.end),
                    }
                }],
            });
            if let Some(fix) = &d.fix {
                let lines = abap_syntax::LineIndex::new(&file.text);
                result["fixes"] = json!([{
                    "description": { "text": fix.title },
                    "artifactChanges": [{
                        "artifactLocation": { "uri": file.rel, "uriBaseId": "%SRCROOT%" },
                        "replacements": fix.edits.iter().map(|e| json!({
                            "deletedRegion": region(&lines.position(e.span.start), &lines.position(e.span.end)),
                            "insertedContent": { "text": e.replacement },
                        })).collect::<Vec<_>>(),
                    }],
                }]);
            }
            result
        })
        .collect();
    let value = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "kirigami",
                    "version": VERSION,
                    "informationUri": "https://github.com/nimble-123/kirigami",
                    "rules": rules,
                }
            },
            "columnKind": "utf16CodeUnits",
            "results": results,
        }],
    });
    let mut s = serde_json::to_string_pretty(&value).unwrap_or_default();
    s.push('\n');
    s
}
