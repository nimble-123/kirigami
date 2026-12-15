//! `remove_descriptions`: descriptions of methods, attributes and
//! parameters in the metadata of classes and interfaces.

use crate::util::{global_class, is_exception_class};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::xml::{blocks, element};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "remove_descriptions",
    title: "Remove descriptions",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports descriptions of methods, attributes, parameters and exceptions in \
                  the metadata of classes and interfaces; ABAP Doc documents them instead. \
                  Class descriptions stay, see `description_empty`.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "ignore_exceptions", description: "Skip global exception classes." },
        OptionDoc {
            name: "ignore_workflow",
            description: "Skip global classes that implement `IF_WORKFLOW` (default true).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RemoveDescriptions {
    pub ignore_exceptions: bool,
    pub ignore_workflow: bool,
}

impl Default for RemoveDescriptions {
    fn default() -> Self {
        RemoveDescriptions {
            ignore_exceptions: false,
            ignore_workflow: true,
        }
    }
}

impl Rule for RemoveDescriptions {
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
        match name.object_type.as_str() {
            "CLAS" => {
                let Some(def) = global_class(cx) else { return };
                if self.ignore_exceptions && is_exception_class(cx.registry, def) {
                    return;
                }
                if self.ignore_workflow && def.interfaces.iter().any(|i| i.name.is("IF_WORKFLOW")) {
                    return;
                }
            }
            "INTF" => {}
            _ => return,
        }
        let Some(values) = element(cx.text(), "asx:values") else { return };
        let mut names: Vec<String> = Vec::new();
        let field = |block: &str, tag: &str| {
            element(block, tag).map_or_else(|| "undefined".to_string(), |v| kirigami_semantic::xml::unescape(v))
        };
        if let Some(d) = element(values, "DESCRIPTIONS") {
            for b in blocks(d, "SEOCOMPOTX") {
                names.push(field(b, "CMPNAME"));
            }
        }
        if let Some(d) = element(values, "DESCRIPTIONS_SUB") {
            for b in blocks(d, "SEOSUBCOTX") {
                names.push(format!("{}/{}", field(b, "CMPNAME"), field(b, "SCONAME")));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for n in names {
            if seen.insert(n.clone()) {
                cx.report(Span::empty(0), format!("Remove description for {n}"));
            }
        }
    }
}

declare_rule!(RemoveDescriptions);
