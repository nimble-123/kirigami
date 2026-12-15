//! `release_idoc`: IDoc types and segments must be released.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "release_idoc",
    title: "Release IDoc",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "IDoc types (`IDOC`) and segments (tables with a `SEGMENTDEFINITION`) must \
                  have the status released (`<CLOSED>X</CLOSED>`).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReleaseIdoc {}

impl Rule for ReleaseIdoc {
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
        if !name.is_main() || name.language != Language::Xml {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let raw = cx.text();
        let relevant = match name.object_type.as_str() {
            "IDOC" => true,
            "TABL" => raw.contains("<SEGMENTDEFINITION>"),
            _ => false,
        };
        if !relevant || raw.contains("<CLOSED>X</CLOSED>") {
            return;
        }
        // abaplint reports on the first file of the object
        let Some(first) = registry.first_file(object) else { return };
        if first == cx.file.id {
            cx.report(Span::empty(0), "Idoc type/segement status must be set to released");
        }
    }
}

declare_rule!(ReleaseIdoc);
