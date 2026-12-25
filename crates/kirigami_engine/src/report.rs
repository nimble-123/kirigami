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
    /// Workflow commands for annotations in GitHub Actions.
    Github,
    /// Compact, with the next step, for AI agents and the MCP server.
    Agent,
    /// abaplint's JSON (`abaplint --format json`), for tools built on it.
    Abaplint,
}

impl Format {
    pub const ALL: &'static [Format] = &[
        Format::Pretty,
        Format::Compact,
        Format::Json,
        Format::Sarif,
        Format::Github,
        Format::Agent,
        Format::Abaplint,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Format::Pretty => "pretty",
            Format::Compact => "compact",
            Format::Json => "json",
            Format::Sarif => "sarif",
            Format::Github => "github",
            Format::Agent => "agent",
            Format::Abaplint => "abaplint",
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
        Format::Github => github(report),
        Format::Agent => agent(report, config),
        Format::Abaplint => abaplint_json(report),
    }
}

/// The 64-bit FNV-1a hash; stable across platforms and releases.
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A stable identity per finding, for baselines and code scanning: a hash
/// of the rule, the path relative to the root, the text of the finding's
/// line with its whitespace collapsed, and the number of findings before it
/// with the same three. Line numbers are not part of it, so inserting
/// lines above a finding keeps it; it changes when the line itself changes.
pub fn fingerprints(report: &Report) -> Vec<String> {
    let mut seen: std::collections::HashMap<(usize, &str, String), u32> =
        std::collections::HashMap::new();
    report
        .diagnostics
        .iter()
        .map(|d| {
            let file = &report.files[d.file];
            let line = file
                .text
                .lines()
                .nth(d.start.line.saturating_sub(1) as usize)
                .unwrap_or("");
            let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
            let n = seen.entry((d.file, d.rule, line.clone())).or_default();
            let key = format!("{}\u{0}{}\u{0}{}\u{0}{}", d.rule, file.rel, line, n);
            *n += 1;
            format!("{:016x}", fnv1a(key.as_bytes()))
        })
        .collect()
}

/// abaplint's JSON: `[{description, key, file, start, end, severity}]`
/// with 1-based rows and columns.
fn abaplint_json(report: &Report) -> String {
    let severity = |s: Severity| match s {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Info => "Info",
    };
    let issues: Vec<Value> = report
        .diagnostics
        .iter()
        .map(|d| {
            json!({
                "description": d.message,
                "key": d.rule,
                "file": report.files[d.file].path,
                "start": { "row": d.start.line, "col": d.start.column },
                "end": { "row": d.end.line, "col": d.end.column },
                "severity": severity(d.severity),
            })
        })
        .collect();
    // korsai-ignore[silent-error]: plain JSON values always serialize
    let mut s = serde_json::to_string(&issues).unwrap_or_default();
    s.push('\n');
    s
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

fn diagnostic_json(report: &Report, d: &Diagnostic, fingerprint: &str) -> Value {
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
        "fingerprint": fingerprint,
        "fix": fix,
    })
}

fn json_report(report: &Report) -> String {
    let prints = fingerprints(report);
    let value = json!({
        "version": JSON_SCHEMA_VERSION,
        "tool": { "name": "kirigami", "version": VERSION },
        "summary": {
            "files": report.files.len(),
            "errors": report.count(Severity::Error),
            "warnings": report.count(Severity::Warning),
            "infos": report.count(Severity::Info),
        },
        "diagnostics": report
            .diagnostics
            .iter()
            .zip(&prints)
            .map(|(d, p)| diagnostic_json(report, d, p))
            .collect::<Vec<_>>(),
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

/// The SARIF `security-severity` of the security rules, on GitHub's scale
/// (0.0 to 10.0: from 7.0 high, from 4.0 medium, else low).
const SECURITY_SEVERITY: &[(&str, &str)] = &[
    ("dangerous_statement", "8.0"),
    ("forbidden_kernel_write", "6.0"),
    ("no_dynamic_stuff", "5.0"),
];

/// The `properties` of a SARIF rule: its group, its tags and, for rules of
/// the security group, the tag `security` and a `security-severity`.
fn sarif_properties(meta: &kirigami_rules::Meta) -> Value {
    let mut tags: Vec<&str> = vec![meta.group.as_str()];
    tags.extend(meta.tags.iter().map(|t| t.as_str()));
    tags.sort_unstable();
    tags.dedup();
    let mut properties = json!({ "group": meta.group.as_str(), "tags": tags });
    if meta.group == kirigami_rules::Group::Security {
        let severity = SECURITY_SEVERITY
            .iter()
            .find(|(id, _)| *id == meta.id)
            .map_or("5.0", |(_, s)| *s);
        properties["security-severity"] = json!(severity);
    }
    properties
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
                "properties": sarif_properties(r.entry.meta),
            }),
            None => json!({
                "id": id,
                "shortDescription": { "text": "Internal error of a rule" },
                "defaultConfiguration": { "level": "error" },
            }),
        })
        .collect();
    let prints = fingerprints(report);
    let results: Vec<Value> = report
        .diagnostics
        .iter()
        .zip(&prints)
        .map(|(d, print)| {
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
                "partialFingerprints": { "kirigami/v1": print },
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

/// Escapes the message of a workflow command.
fn escape_data(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes a property of a workflow command.
fn escape_property(s: &str) -> String {
    escape_data(s).replace(':', "%3A").replace(',', "%2C")
}

fn github(report: &Report) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        let command = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "notice",
        };
        let mut message = d.message.clone();
        if let Some(fix) = &d.fix {
            message.push_str(&format!(" (fix available: {})", fix.title));
        }
        let _ = writeln!(
            out,
            "::{command} file={},line={},col={},endLine={},endColumn={},title={}::{}",
            escape_property(&report.files[d.file].path),
            d.start.line,
            d.start.column,
            d.end.line,
            d.end.column,
            escape_property(&format!("kirigami {}", d.rule)),
            escape_data(&message),
        );
    }
    out
}

fn agent(report: &Report, config: &Config) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        let file = &report.files[d.file];
        let _ = writeln!(
            out,
            "{}:{}:{}: {} {}: {}",
            file.path, d.start.line, d.start.column, d.severity, d.rule, d.message
        );
        let lines = abap_syntax::LineIndex::new(&file.text);
        let index = d.start.line.saturating_sub(1) as usize;
        let line = if index < lines.line_count() {
            lines.line_text(index).trim_end()
        } else {
            ""
        };
        if !line.trim().is_empty() {
            let _ = writeln!(out, "  | {}", line.trim_start());
        }
        match &d.fix {
            Some(fix) if fix.safe => {
                let _ = writeln!(
                    out,
                    "  next: {} (safe fix; `kirigami fix` applies it)",
                    fix.title
                );
            }
            Some(fix) => {
                let _ = writeln!(out, "  next: {} (fix needs review)", fix.title);
            }
            None => {
                let meta = config.rule(d.rule).map(|r| r.entry.meta);
                let suppress = meta.and_then(|m| {
                    m.pragma
                        .map(|p| format!("##{p}"))
                        .or_else(|| m.pseudo_comment.map(|p| format!("\"#EC {p}")))
                });
                let _ = match suppress {
                    Some(s) => writeln!(
                        out,
                        "  next: change the code; if intended, suppress with {s}"
                    ),
                    None => writeln!(out, "  next: change the code"),
                };
            }
        }
    }
    let _ = writeln!(out, "{}", summary(report));
    out
}
