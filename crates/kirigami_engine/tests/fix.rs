//! `kirigami fix`: safe fixes, overlaps, idempotence and files that must not
//! get worse (FR-14, QS-7).

use abap_syntax::{Severity, Span};
use kirigami_engine::{ActiveRule, Config, Input, apply_edits, fix};
use kirigami_parser::abap::ast::Statement;
use kirigami_rules::{Context, Fix, Group, Interests, Meta, Rule, RuleEntry, TextEdit};
use serde::{Deserialize, Serialize};

fn input(path: &str, text: &str) -> Input {
    Input::new(path, text.as_bytes().to_vec())
}

fn all() -> Config {
    Config::from_toml("extends = \"all\"", ".").unwrap()
}

fn with_rule<T: Rule + Default + Serialize + for<'de> Deserialize<'de>>() -> Config {
    let mut config = Config::from_toml("", ".").unwrap();
    config.rules.clear();
    let entry: &'static RuleEntry = Box::leak(Box::new(RuleEntry::of::<T>()));
    config.rules.push(ActiveRule::new(
        entry,
        Box::new(T::default()),
        entry.meta.severity,
    ));
    config
}

const OBSOLETE: &str =
    "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nMOVE a TO b.\nIF a EQ b.\nENDIF.\n";

#[test]
fn safe_fixes_are_applied_and_the_findings_are_gone() {
    let outcome = fix(&all(), vec![input("zr.prog.abap", OBSOLETE)]);
    assert_eq!(outcome.files.len(), 1);
    assert_eq!(outcome.applied(), 2);
    assert_eq!(
        String::from_utf8(outcome.files[0].fixed.clone()).unwrap(),
        "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nb = a.\nIF a = b.\nENDIF.\n"
    );
    assert!(
        outcome.report.diagnostics.iter().all(|d| d.fix.is_none()),
        "{:?}",
        outcome.report.diagnostics
    );
}

#[test]
fn a_second_fix_changes_nothing() {
    let config = all();
    let first = fix(&config, vec![input("zr.prog.abap", OBSOLETE)]);
    let fixed = first.files[0].fixed.clone();
    let second = fix(&config, vec![Input::new("zr.prog.abap", fixed)]);
    assert!(second.files.is_empty());
    assert_eq!(second.applied(), 0);
}

#[test]
fn the_encoding_of_the_file_is_kept() {
    let crlf = format!("\u{feff}{}", OBSOLETE.replace('\n', "\r\n"));
    let outcome = fix(&all(), vec![input("zr.prog.abap", &crlf)]);
    let fixed = &outcome.files[0].fixed;
    assert!(fixed.starts_with(&[0xEF, 0xBB, 0xBF]));
    let text = String::from_utf8(fixed[3..].to_vec()).unwrap();
    assert!(text.contains("b = a.\r\nIF a = b.\r\n"), "{text:?}");
}

#[test]
fn dependencies_are_never_fixed() {
    let mut dep = input("deps/zdep.prog.abap", OBSOLETE);
    dep.dependency = true;
    let outcome = fix(&all(), vec![dep]);
    assert!(outcome.files.is_empty());
}

#[test]
fn edits_are_applied_in_order_and_clamped() {
    let edits = [
        TextEdit::replace(Span::new(4, 5), "X"),
        TextEdit::insert(0, ">"),
        TextEdit::delete(Span::new(8, 100)),
    ];
    assert_eq!(apply_edits("abcdefghij", &edits), ">abcdXfgh");
}

static OVERLAP_META: Meta = Meta {
    id: "test_overlapping_fixes",
    title: "Overlapping fixes",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

/// Reports every `CLEAR` twice, with fixes that touch the same bytes.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Overlapping {}

impl Rule for Overlapping {
    fn meta(&self) -> &'static Meta {
        &OVERLAP_META
    }
    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }
    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        if stmt.keywords() != "CLEAR" {
            return;
        }
        let span = kirigami_rules::util::statement_span(stmt);
        let word = Span::new(span.start, span.start + 5);
        cx.report_with_fix(
            word,
            "first",
            Fix::safe("lower", vec![TextEdit::replace(word, "clear")]),
        );
        cx.report_with_fix(
            word,
            "second",
            Fix::safe("other", vec![TextEdit::replace(word, "FREE ")]),
        );
    }
}

#[test]
fn overlapping_fixes_are_dropped_and_the_rounds_end() {
    let outcome = fix(
        &with_rule::<Overlapping>(),
        vec![input("zr.prog.abap", "CLEAR a.\n")],
    );
    assert_eq!(outcome.files.len(), 1);
    // `first` sorts first and wins; in the next round the same fix changes
    // nothing, so the overlapping `second` never applies
    let text = String::from_utf8(outcome.files[0].fixed.clone()).unwrap();
    assert_eq!(text, "clear a.\n");
    assert_eq!(outcome.applied(), 1);
}

static BREAKS_META: Meta = Meta {
    id: "test_breaking_fix",
    title: "Breaking fix",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

/// Offers a fix that removes the period of every statement.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Breaks {}

impl Rule for Breaks {
    fn meta(&self) -> &'static Meta {
        &BREAKS_META
    }
    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }
    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        if let Some(period) = stmt.period() {
            let span = kirigami_parser::span_of(period.text_range());
            cx.report_with_fix(
                span,
                "period",
                Fix::safe("remove the period", vec![TextEdit::delete(span)]),
            );
        }
    }
}

#[test]
fn a_fix_that_breaks_the_syntax_is_not_written() {
    let outcome = fix(
        &with_rule::<Breaks>(),
        vec![input("zr.prog.abap", "DATA a TYPE i.\nCLEAR a.\n")],
    );
    assert!(outcome.files.is_empty());
    assert_eq!(outcome.report.diagnostics.len(), 2);
}
