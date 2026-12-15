//! `index_completely_contained`: a secondary index of a table whose
//! fields are all in another index.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::{Language, xml};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "index_completely_contained",
    title: "Check if database table indexes are completely contained",
    group: Group::Performance,
    tags: &[],
    severity: Severity::Warning,
    description: "If a secondary index is completely contained in another secondary index, it can \
                  be removed.",
    bad_example: "Index Z01 on (A, B) and index Z02 on (A, B, C) of the same table.",
    good_example: "Only index Z02 on (A, B, C).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IndexCompletelyContained {}

impl Rule for IndexCompletelyContained {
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
        if !cx.file.name.is_some_and(|n| n.object_type == "TABL" && n.language == Language::Xml) {
            return;
        }
        let registry = cx.registry;
        if registry.object_of(cx.file.id).and_then(|o| registry.first_file(o)) != Some(cx.file.id) {
            return;
        }
        let Ok(root) = xml::parse(cx.text()) else { return };
        let Some(values) = root.at(&["asx:abap", "asx:values"]) else { return };
        let list = |outer: &'static str| -> Vec<&xml::Element> {
            values.child(outer).map(|e| e.all(outer).collect()).unwrap_or_default()
        };
        let fields = list("DD17V");
        let indexes: Vec<(String, Vec<&str>)> = list("DD12V")
            .into_iter()
            .filter_map(|i| i.value("INDEXNAME"))
            .map(|name| {
                let own = fields
                    .iter()
                    .filter(|f| f.value("INDEXNAME") == Some(name))
                    .filter_map(|f| f.value("FIELDNAME"))
                    .collect();
                (name.to_string(), own)
            })
            .collect();
        for (i, (a, fields_a)) in indexes.iter().enumerate() {
            for (j, (b, fields_b)) in indexes.iter().enumerate() {
                if i != j && fields_a.iter().all(|f| fields_b.contains(f)) {
                    cx.report(Span::empty(0), format!("Index \"{a}\" is completely contained in index \"{b}\""));
                }
            }
        }
    }
}

declare_rule!(IndexCompletelyContained);
