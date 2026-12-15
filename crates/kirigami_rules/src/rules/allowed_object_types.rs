//! `allowed_object_types`: restricts the object types of a project.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Source, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::xml;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

static META: Meta = Meta {
    id: "allowed_object_types",
    title: "Check allowed object types",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Restricts the object types of the project to `allowed`, a list of R3TR \
                  types like `[\"CLAS\", \"INTF\"]`. `allowed_names` accepts single objects of \
                  other types by name (regular expressions per type, case-insensitive; for \
                  SICF also the URL of the service).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "allowed",
            description: "The allowed object types, like `[\"CLAS\", \"INTF\"]`.",
        },
        OptionDoc {
            name: "allowed_names",
            description: "Exceptions per object type: names matching one of the regular \
                          expressions, like `{ TABL = [\"^zfoo_t_01$\"] }`.",
        },
    ],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AllowedObjectTypes {
    pub allowed: Vec<String>,
    #[serde(alias = "allowedNames")]
    pub allowed_names: BTreeMap<String, Vec<String>>,
}

impl AllowedObjectTypes {
    fn names_for(&self, object_type: &str) -> &[String] {
        self.allowed_names
            .iter()
            .find(|(k, _)| k.to_ascii_uppercase() == object_type)
            .map_or(&[], |(_, v)| v.as_slice())
    }
}

impl Rule for AllowedObjectTypes {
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
        if self.allowed.is_empty() && self.allowed_names.is_empty() {
            return;
        }
        let Some(name) = cx.file.name else { return };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let object_type = name.object_type.as_str();
        if self.allowed.iter().any(|a| a == object_type) {
            return;
        }
        let patterns = self.names_for(object_type);
        let mut candidates = vec![name.object_name.to_string()];
        if object_type == "SICF"
            && matches!(cx.file.source, Source::Xml)
            && let Some(url) = xml::element(cx.text(), "URL")
        {
            candidates.push(xml::unescape(url));
        }
        let allowed_name = patterns.iter().any(|p| {
            RegexBuilder::new(p)
                .case_insensitive(true)
                .build()
                .is_ok_and(|r| candidates.iter().any(|c| r.is_match(c)))
        });
        if allowed_name {
            return;
        }
        let message = if patterns.is_empty() {
            format!("Object type {object_type} not allowed")
        } else {
            format!(
                "Object type {object_type} not allowed, except for names matching {}",
                patterns.join(", ")
            )
        };
        cx.report(Span::empty(0), message);
    }
}

declare_rule!(AllowedObjectTypes);
