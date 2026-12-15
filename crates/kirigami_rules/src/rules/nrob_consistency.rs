//! `nrob_consistency`: number range objects with a high warning
//! percentage or an unknown domain.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::xml::element;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "nrob_consistency",
    title: "Number range consistency",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports number range objects (`NROB`) whose warning percentage is over 50 \
                  and whose domain (`DOMLEN`) is in the error namespace but not in the \
                  project.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NrobConsistency {}

impl Rule for NrobConsistency {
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
        if !name.is_main() || name.language != Language::Xml || name.object_type != "NROB" {
            return;
        }
        let Some(attributes) = element(cx.text(), "ATTRIBUTES") else { return };
        let percentage = element(attributes, "PERCENTAGE").and_then(|p| p.trim().parse::<f64>().ok());
        let domain = element(attributes, "DOMLEN").map(str::trim).filter(|d| !d.is_empty());
        if percentage.is_some_and(|p| p > 50.0) {
            cx.report(Span::empty(0), "Percentage more than 50");
        }
        if let Some(domain) = domain
            && cx.settings.error_namespace.contains(domain)
            && cx.registry.find("DOMA", domain).is_none()
        {
            cx.report(Span::empty(0), format!("Domain {domain} not found"));
        }
    }
}

declare_rule!(NrobConsistency);
