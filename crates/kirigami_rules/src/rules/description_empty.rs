//! `description_empty`: classes and interfaces without a description.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "description_empty",
    title: "Description in class must exist",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports classes and interfaces whose metadata has no description, or that \
                  have no metadata file.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DescriptionEmpty {}

impl Rule for DescriptionEmpty {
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
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let obj = registry.object(object);
        let clas = obj.object_type == "CLAS";
        if !(clas || obj.object_type == "INTF") || registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let xml = registry.files_of(object).find(|(_, i)| i.metadata).map(|(_, i)| i);
        let description = match xml {
            None => None,
            Some(i) if clas => i.description.clone(),
            Some(i) => Some(i.description.clone().unwrap_or_default()),
        };
        let message = match description.as_deref() {
            None => format!("Description empty in {}, class XML file not found", obj.name),
            Some("") => format!("Description empty in {}", obj.name),
            Some(_) => return,
        };
        cx.report(Span::empty(0), message);
    }
}

declare_rule!(DescriptionEmpty);
