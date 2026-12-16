//! `easy_to_find_messages`: messages of a message class that no `MESSAGE`
//! refers to statically, or that several statements use.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static META: Meta = Meta {
    id: "easy_to_find_messages",
    title: "Easy to find messages",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports messages of a message class (MSAG) that no `MESSAGE` or `RAISE … \
                  MESSAGE` refers to statically, and messages that more than one statement \
                  uses: each message should be used exactly once, so that its where-used list \
                  leads to the one place that sends it. Only static references count \
                  (`e001(zmsg)`, `ID 'ZMSG' TYPE 'E' NUMBER '001'`).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EasyToFindMessages {}

impl Rule for EasyToFindMessages {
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
        let Some(name) = cx.file.name else { return };
        if name.object_type != "MSAG" || !name.is_main() || name.language != Language::Xml {
            return;
        }
        let registry = cx.registry;
        let class = name.object_name.to_ascii_uppercase();
        let info = registry.info(cx.file.id);
        if info.messages.is_empty() {
            return;
        }
        let mut uses: HashMap<&str, usize> = HashMap::new();
        for object in 0..registry.objects().len() {
            for (_, i) in registry.files_of(object) {
                for (c, number) in &i.message_refs {
                    if *c == class {
                        *uses.entry(number.as_str()).or_default() += 1;
                    }
                }
            }
        }
        let mut out = Vec::new();
        for m in &info.messages {
            match uses.get(m.number.as_str()).copied().unwrap_or(0) {
                0 => out.push(format!("Message {} not statically referenced", m.number)),
                1 => {}
                _ => out.push(format!("Message {} referenced more than once", m.number)),
            }
        }
        for message in out {
            cx.report(Span::empty(0), message);
        }
    }
}

declare_rule!(EasyToFindMessages);
