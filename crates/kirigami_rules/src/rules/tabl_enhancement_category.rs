//! `tabl_enhancement_category`: tables and structures without enhancement
//! category.

use crate::{Context, Group, Interests, Meta, Rule, Source, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::xml;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "tabl_enhancement_category",
    title: "TABL enhancement category must be set",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports tables and structures whose enhancement category is 'not \
                  classified' (`DD02V-EXCLASS` empty or 0). SAP note 3063227 changes the \
                  default to 'cannot be enhanced'.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TablEnhancementCategory {}

impl Rule for TablEnhancementCategory {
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
        let Some(name) = cx.file.name.filter(|n| n.object_type == "TABL") else { return };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let category = match cx.file.source {
            Source::Xml => xml::element(cx.text(), "DD02V").and_then(|d| xml::element(d, "EXCLASS")),
            _ => None,
        };
        if category.is_none_or(|c| c == "0") {
            cx.report(
                Span::empty(0),
                format!("TABL enhancement category not classified in {}", name.object_name),
            );
        }
    }
}

declare_rule!(TablEnhancementCategory);
