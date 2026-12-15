//! `aff_and_xml`: an object with both an AFF JSON and an XML file.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "aff_and_xml",
    title: "AFF and XML",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports objects that have both metadata in the ABAP file format \
                  (`<name>.<type>.json`) and abapGit XML (`<name>.<type>.xml`).",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AffAndXml {}

impl Rule for AffAndXml {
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
        let Some(name) = cx.file.name.filter(|n| n.language == Language::Xml && n.is_main()) else {
            return;
        };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let json = registry.files_of(object).any(|(f, _)| {
            registry
                .name_of(f)
                .is_some_and(|n| n.language == Language::Json && n.is_main())
        });
        let _ = name;
        if json {
            cx.report(Span::empty(0), "Object has both AFF JSON and XML files, remove the XML");
        }
    }
}

declare_rule!(AffAndXml);
