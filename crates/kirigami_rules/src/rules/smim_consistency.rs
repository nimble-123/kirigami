//! `smim_consistency`: the parent folder of a MIME object must exist.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "smim_consistency",
    title: "SMIM consistency check",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "The parent folder of each MIME object (`SMIM`) must be in the project; the \
                  system folder `/SAP/PUBLIC` is always allowed.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmimConsistency {}

impl Rule for SmimConsistency {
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
        if registry.object(object).object_type != "SMIM" || registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let url = registry
            .files_of(object)
            .find(|(f, i)| i.metadata && registry.name_of(*f).is_some_and(|n| n.language == Language::Xml))
            .and_then(|(_, i)| i.mime_url.clone())
            .unwrap_or_default();
        let base = match url.rfind('/') {
            Some(i) => &url[..i],
            None => "",
        };
        if base.is_empty() || base == "/SAP/PUBLIC" {
            return;
        }
        let found = registry.objects().iter().enumerate().any(|(id, o)| {
            o.object_type == "SMIM"
                && registry
                    .files_of(id)
                    .any(|(_, i)| i.metadata && i.mime_folder && i.mime_url.as_deref() == Some(base))
        });
        if !found {
            cx.report(Span::empty(0), format!("Parent folder \"{base}\" not found"));
        }
    }
}

declare_rule!(SmimConsistency);
