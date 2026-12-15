//! `sicf_consistency`: the handler classes of ICF services.

use crate::util::find_global_class;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::xml::parse;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sicf_consistency",
    title: "SICF consistency",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Checks the handler classes of ICF services (`SICF`): a handler in the error \
                  namespace must exist, have no syntax errors and implement \
                  `IF_HTTP_EXTENSION`, itself or through a superclass.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc { name: "skip_names", description: "Handler classes to skip, case insensitive." }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SicfConsistency {
    pub skip_names: Vec<String>,
}

impl Rule for SicfConsistency {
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
        let Some(name) = cx.file.name else { return };
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if name.object_type != "SICF"
            || name.language != Language::Xml
            || registry.first_file(object) != Some(cx.file.id)
        {
            return;
        }
        let Ok(root) = parse(cx.text()) else { return };
        let Some(table) = root.at(&["asx:abap", "asx:values", "ICFHANDLER_TABLE"]) else {
            return;
        };
        let handlers: Vec<String> = table
            .all("ICFHANDLER")
            .filter_map(|h| h.child("ICFHANDLER"))
            .map(|h| h.text.clone())
            .collect();
        let mut out = Vec::new();
        for h in handlers {
            if registry.find("CLAS", &h).is_none() {
                if self.skip_names.iter().any(|s| s.eq_ignore_ascii_case(&h)) {
                    continue;
                }
                if cx.settings.error_namespace.contains(&h) {
                    out.push(format!("Handler class {h} not found"));
                }
                continue;
            }
            let Some(def) = find_global_class(registry, &h) else {
                out.push(format!("Syntax error in class {h}"));
                continue;
            };
            let mut implements = def.interfaces.iter().any(|i| i.name.is("IF_HTTP_EXTENSION"));
            let mut superclass = def.superclass.clone();
            while let Some(sup) = superclass.take()
                && !implements
            {
                let Some(d) = find_global_class(registry, &sup) else { break };
                implements = d.interfaces.iter().any(|i| i.name.is("IF_HTTP_EXTENSION"));
                superclass = d.superclass.clone();
            }
            if !implements {
                out.push(format!("Handler class {h} must implement IF_HTTP_EXTENSION"));
            }
        }
        for message in out {
            cx.report(Span::empty(0), message);
        }
    }
}

declare_rule!(SicfConsistency);
