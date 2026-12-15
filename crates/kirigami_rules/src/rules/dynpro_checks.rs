//! `dynpro_checks`: consistency of the screens in program and function
//! group metadata.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::{Language, xml};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "dynpro_checks",
    title: "Dynpro Checks",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks the screens of programs and function groups: push buttons at most 132 \
                  long, no overlapping elements, flow logic in the metadata or in a screen file \
                  (`zfoo.prog.screen_0100.abap`), a screen for each screen file, and a subscreen \
                  area of the tabstrip for each tab title.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DynproChecks {}

struct Field {
    name: Option<String>,
    kind: String,
    cont_type: String,
    cont_name: Option<String>,
    length: i64,
    vislength: i64,
    line: i64,
    column: i64,
    height: i64,
    ref_field: Option<String>,
}

struct Container {
    kind: String,
    name: String,
    element_of: Option<String>,
}

struct Dynpro {
    number: String,
    fields: Vec<Field>,
    containers: Vec<Container>,
    flow_logic: bool,
}

fn value(text: &str, tag: &str) -> Option<String> {
    xml::element(text, tag).map(xml::unescape)
}

/// A text value; blank counts as missing.
fn text(text: &str, tag: &str) -> Option<String> {
    value(text, tag).filter(|v| !v.trim().is_empty())
}

fn number(text: &str, tag: &str) -> i64 {
    value(text, tag).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

fn dynpros(metadata: &str) -> Vec<Dynpro> {
    let Some(list) = xml::element(metadata, "DYNPROS") else { return Vec::new() };
    let mut out = Vec::new();
    for item in xml::blocks(list, "item") {
        let Some(header) = xml::element(item, "HEADER") else { continue };
        let fields = xml::element(item, "FIELDS")
            .map(|f| xml::blocks(f, "RPY_DYFATC"))
            .unwrap_or_default()
            .into_iter()
            .map(|f| Field {
                name: value(f, "NAME"),
                kind: value(f, "TYPE").unwrap_or_default(),
                cont_type: value(f, "CONT_TYPE").unwrap_or_default(),
                cont_name: text(f, "CONT_NAME"),
                length: number(f, "LENGTH"),
                vislength: number(f, "VISLENGTH"),
                line: number(f, "LINE"),
                column: number(f, "COLUMN"),
                height: number(f, "HEIGHT"),
                ref_field: text(f, "REF_FIELD"),
            })
            .collect();
        let containers = xml::element(item, "CONTAINERS")
            .map(|c| xml::blocks(c, "RPY_DYCATT"))
            .unwrap_or_default()
            .into_iter()
            .map(|c| Container {
                kind: value(c, "TYPE").unwrap_or_default(),
                name: value(c, "NAME").unwrap_or_default(),
                element_of: text(c, "ELEMENT_OF"),
            })
            .collect();
        out.push(Dynpro {
            number: value(header, "SCREEN").unwrap_or_default(),
            fields,
            containers,
            flow_logic: xml::element(item, "FLOW_LOGIC")
                .is_some_and(|f| !xml::blocks(f, "RPY_DYFLOW").is_empty()),
        });
    }
    out
}

fn pad(number: &str) -> String {
    format!("{:0>4}", number.trim())
}

fn is_frame(f: &Field) -> bool {
    f.kind == "FRAME" || f.kind == "FRAME_TMPL"
}

fn relative(f: &Field) -> bool {
    matches!(f.cont_type.as_str(), "TABLE_CTRL" | "LOOP" | "STRIP_CTRL")
}

fn overlaps(a: &Field, b: &Field) -> bool {
    if a.line == 0 || b.line == 0 || a.column == 0 || b.column == 0 {
        return false;
    }
    let a_last = a.line + a.height.max(1) - 1;
    let b_last = b.line + b.height.max(1) - 1;
    if a_last < b.line || b_last < a.line {
        return false;
    }
    let width = |f: &Field| (if f.vislength != 0 { f.vislength } else { f.length }).max(1);
    let a_end = a.column + width(a) - 1;
    let b_end = b.column + width(b) - 1;
    a.column <= b_end && b.column <= a_end
}

impl Rule for DynproChecks {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            files: true,
            ..Interests::NONE
        }
    }

    fn check_file(&self, cx: &mut Context<'_>) {
        let Some(name) = cx.file.name.filter(|n| matches!(n.object_type.as_str(), "PROG" | "FUGR")) else {
            return;
        };
        if name.language == Language::FlowLogic {
            Self::check_screen_file(cx);
            return;
        }
        if name.language != Language::Xml || !name.is_main() {
            return;
        }
        let dynpros = dynpros(cx.text());
        let mut out: Vec<String> = Vec::new();
        for d in &dynpros {
            for f in &d.fields {
                if f.kind == "PUSH" && f.length > 132 {
                    out.push(format!(
                        "Screen {}, field {} LENGTH longer than 132",
                        d.number,
                        f.name.as_deref().unwrap_or("undefined")
                    ));
                }
            }
            for (i, a) in d.fields.iter().enumerate() {
                if a.name.is_none() || is_frame(a) || relative(a) {
                    continue;
                }
                for b in &d.fields[i + 1..] {
                    if b.name.is_none() || is_frame(b) || relative(b) || !overlaps(a, b) {
                        continue;
                    }
                    out.push(format!(
                        "Screen {}, {} {} and {} {} are overlapping",
                        d.number,
                        a.kind,
                        a.name.as_deref().unwrap_or_default(),
                        b.kind,
                        b.name.as_deref().unwrap_or_default()
                    ));
                }
            }
            for f in d.fields.iter().filter(|f| f.kind == "PUSH" && f.cont_type == "STRIP_CTRL") {
                let field = f.name.as_deref().unwrap_or("undefined");
                let message = match &f.ref_field {
                    None => Some(format!(
                        "Screen {}, no subscreen is assigned to tabstrip pushbutton {field}",
                        d.number
                    )),
                    Some(r) => {
                        let found = d.containers.iter().any(|c| {
                            c.kind == "SUBSCREEN"
                                && c.name.eq_ignore_ascii_case(r)
                                && f.cont_name.as_ref().is_none_or(|n| {
                                    c.element_of.as_ref().is_some_and(|e| e.eq_ignore_ascii_case(n))
                                })
                        });
                        (!found).then(|| {
                            format!(
                                "Screen {}, tabstrip pushbutton {field} references {r}, which is \
                                 not a subscreen area of tabstrip {}",
                                d.number,
                                f.cont_name.as_deref().unwrap_or("undefined")
                            )
                        })
                    }
                };
                out.extend(message);
            }
        }
        // flow logic
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let mut screens = Vec::new();
        for (f, _) in registry.files_of(object) {
            let Some(n) = registry.name_of(f) else { continue };
            if !n.language.is_abap() {
                continue;
            }
            let Some(number) = n.part.as_deref().and_then(|p| p.strip_prefix("screen_")) else {
                continue;
            };
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
                screens.push(pad(number));
            }
        }
        let kind = name.object_type.to_ascii_lowercase();
        for d in &dynpros {
            let number = pad(&d.number);
            if d.flow_logic || screens.contains(&number) {
                continue;
            }
            out.push(format!(
                "Screen {number}, flow logic missing, expected file {}.{kind}.screen_{number}.abap",
                name.object_name.to_ascii_lowercase().replace('/', "#")
            ));
        }
        for message in out {
            cx.report(Span::empty(0), message);
        }
    }
}

impl DynproChecks {
    /// A screen file without a screen in the metadata.
    fn check_screen_file(cx: &mut Context<'_>) {
        let Some(number) = cx
            .file
            .name
            .and_then(|n| n.part.as_deref())
            .and_then(|p| p.strip_prefix("screen_"))
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        else {
            return;
        };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let number = pad(number);
        let mut xml = false;
        let mut known = false;
        for (f, info) in registry.files_of(object) {
            if registry.name_of(f).is_some_and(|n| n.language == Language::Xml && n.is_main()) {
                xml = true;
                known |= info.dynpros.contains(&number);
            }
        }
        if xml && !known {
            let message = format!("Screen file {} has no dynpro {number} in the XML", cx.file.path);
            cx.report(Span::empty(0), message);
        }
    }
}

declare_rule!(DynproChecks);
