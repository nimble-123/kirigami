//! `msag_consistency`: the messages of a message class are valid.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Source, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::xml::{self, placeholder_count};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "msag_consistency",
    title: "MSAG consistency check",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Checks the messages of a message class: numbers of 3 digits, unique and \
                  sorted, texts not empty and at most 73 characters, placeholders `&1` to \
                  `&4` without gaps, and the name of the class.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "numeric_parameters",
        description: "Placeholders must be numbered (&1 … &4) without gaps.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MsagConsistency {
    pub numeric_parameters: bool,
}

impl Default for MsagConsistency {
    fn default() -> MsagConsistency {
        MsagConsistency {
            numeric_parameters: true,
        }
    }
}

impl Rule for MsagConsistency {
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
        let Some(name) = cx.file.name.filter(|n| n.object_type == "MSAG") else { return };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.first_file(object) != Some(cx.file.id) || !matches!(cx.file.source, Source::Xml) {
            return;
        }
        let text = cx.text();
        let obj_name = name.object_name.clone();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut previous: Option<String> = None;
        for m in xml::t100_messages(text) {
            let n = &m.number;
            let three = n.as_bytes().windows(3).any(|w| w.iter().all(u8::is_ascii_digit));
            if !three {
                out.push(format!("Message class invalid: Message number must be 3 digits: message {n}"));
            }
            if m.text.is_empty() {
                out.push(format!("Message text empty: message {n}"));
            }
            if m.text.encode_utf16().count() > 73 {
                out.push(format!("Message text too long (max 73 characters): message {n}"));
            }
            if !seen.insert(n.clone()) {
                out.push(format!("Duplicate message number {n}"));
            }
            if let Some(p) = previous.as_ref().filter(|p| n < *p) {
                out.push(format!(
                    "Messages must be sorted by number in the XML, message {n} comes after {p}"
                ));
            }
            previous = Some(n.clone());
            if self.numeric_parameters {
                let count = placeholder_count(&m.text);
                if count > 4 {
                    out.push(format!("More than 4 placeholders in message {n}"));
                }
                if let Some(i) = (1..=count).find(|i| !m.text.contains(&format!("&{i}"))) {
                    out.push(format!("Expected placeholder &{i} in message {n}"));
                }
            }
            if m.class != obj_name {
                out.push(format!(
                    "Message class \"{}\" does not match filename \"{obj_name}\" for message {n}",
                    m.class
                ));
            }
        }
        let top = xml::element(text, "T100A").and_then(|t| xml::element(t, "ARBGB"));
        if top != Some(obj_name.as_str()) {
            out.push(format!(
                "Message class name \"{}\" does not match filename \"{obj_name}\"",
                top.unwrap_or("undefined")
            ));
        }
        for m in out {
            cx.report(Span::empty(0), m);
        }
    }
}

declare_rule!(MsagConsistency);
