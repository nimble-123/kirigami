//! `abapdoc`: ABAP Doc for public methods and interfaces.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_semantic::info::{Ident, MethodDef, Visibility};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc",
    title: "Check abapdoc",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports public methods of global classes and methods of global interfaces \
                  without ABAP Doc (`\"!`) directly above, and ABAP Doc with empty tags; \
                  redefinitions are fine. Options extend it to local classes and to the \
                  definitions themselves.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! Runs the job\n    METHODS run.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "check_local",
            description: "Also check local classes and interfaces.",
        },
        OptionDoc {
            name: "class_definition",
            description: "Require ABAP Doc above the class definition.",
        },
        OptionDoc {
            name: "interface_definition",
            description: "Require ABAP Doc above the interface definition.",
        },
        OptionDoc {
            name: "ignore_test_classes",
            description: "Skip classes `FOR TESTING` (default on).",
        },
        OptionDoc {
            name: "ignore_constructors",
            description: "Do not require ABAP Doc for `constructor` and `class_constructor`.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Abapdoc {
    pub check_local: bool,
    pub class_definition: bool,
    pub interface_definition: bool,
    pub ignore_test_classes: bool,
    pub ignore_constructors: bool,
}

impl Default for Abapdoc {
    fn default() -> Abapdoc {
        Abapdoc {
            check_local: false,
            class_definition: false,
            interface_definition: false,
            ignore_test_classes: true,
            ignore_constructors: false,
        }
    }
}

static EMPTY_TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"! .*<[^/>]*></"#).expect("valid"));
static ABAPDOC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"!.+$"#).expect("valid"));

fn row(rows: &[&str], i: isize) -> String {
    if i < 0 {
        return String::new();
    }
    rows.get(i as usize).map_or(String::new(), |r| r.trim().to_uppercase())
}

/// The lines above a method name, like abaplint: the line before (or the
/// one before `METHODS` on its own line), and if that is ABAP Doc, the
/// whole block above it. Upper case, trimmed.
fn abapdoc_above(rows: &[&str], line: usize) -> Vec<String> {
    let mut previous = line as isize - 1;
    let mut text = row(rows, previous);
    if text == "METHODS" || text == "CLASS-METHODS" {
        previous -= 1;
        text = row(rows, previous);
    }
    let mut out = vec![text.clone()];
    if text.starts_with("\"!") {
        while previous >= 0 {
            previous -= 1;
            let t = row(rows, previous);
            if !t.starts_with("\"!") {
                break;
            }
            out.push(t);
        }
    }
    out
}

impl Rule for Abapdoc {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &kirigami_parser::abap::ast::SourceFile, cx: &mut Context<'_>) {
        let info = cx.registry.info(cx.file.id);
        let rows: Vec<&str> = cx.text().split('\n').collect();
        let lines = cx.file.lines;
        let has_doc_above = |name: &Ident| {
            let line = lines.line_of(name.span.start) as isize;
            row(&rows, line - 1).starts_with("\"!")
        };
        let mut findings: Vec<(abap_syntax::Span, String)> = Vec::new();
        let mut methods: Vec<&MethodDef> = Vec::new();
        for class in &info.classes {
            if (!self.check_local && !class.is_global) || (self.ignore_test_classes && class.for_testing) {
                continue;
            }
            methods.extend(class.methods.iter().filter(|m| {
                m.visibility == Visibility::Public
                    && !(self.ignore_constructors
                        && (m.name.is("CONSTRUCTOR") || m.name.is("CLASS_CONSTRUCTOR")))
            }));
            if self.class_definition && !has_doc_above(&class.name) {
                findings.push((class.name.span, format!("Missing ABAP Doc for class {}", class.name.name)));
            }
        }
        for interface in &info.interfaces {
            if !self.check_local && !interface.is_global {
                continue;
            }
            methods.extend(interface.methods.iter());
            if self.interface_definition && !has_doc_above(&interface.name) {
                findings.push((
                    interface.name.span,
                    format!("Missing ABAP Doc for interface {}", interface.name.name),
                ));
            }
        }
        for method in methods {
            if method.redefinition {
                continue;
            }
            let texts = abapdoc_above(&rows, lines.line_of(method.name.span.start));
            for (i, text) in texts.iter().enumerate() {
                let name = &method.name.name;
                if EMPTY_TAGS.is_match(text) {
                    findings.push((method.name.span, format!("Empty tag(s) in ABAP Doc for method {name} ({text})")));
                }
                // abaplint compares with the first equal line (indexOf)
                let first = texts.iter().position(|t| t == text).unwrap_or(i);
                if !ABAPDOC.is_match(text) && first == texts.len() - 1 {
                    findings.push((method.name.span, format!("Missing ABAP Doc for method {name}")));
                }
            }
        }
        for (span, message) in findings {
            cx.report(span, message);
        }
    }
}

declare_rule!(Abapdoc);
