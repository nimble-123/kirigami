//! `xml_bom`: XML metadata without a UTF-8 byte order mark.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "xml_bom",
    title: "XML UTF-8 byte order mark",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "abapGit writes XML metadata with a UTF-8 byte order mark; reports the main \
                  XML file of an object without one.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct XmlBom {}

impl Rule for XmlBom {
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
        let xml = cx.file.name.is_some_and(|n| n.language == Language::Xml && n.is_main());
        if xml && !cx.file.bom {
            cx.report(Span::empty(0), "XML file must start with a UTF-8 byte order mark");
        }
    }
}

declare_rule!(XmlBom);
