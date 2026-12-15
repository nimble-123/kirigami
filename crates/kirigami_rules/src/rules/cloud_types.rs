//! `cloud_types`: object types that ABAP Cloud does not support.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cloud_types",
    title: "Check cloud types",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "With `cloud = true`, reports objects of types that ABAP Cloud does not support.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

/// The object types abaplint accepts in ABAP Cloud.
const CLOUD: &[&str] = &[
    "APIS", "APLO", "AUTH", "BDEF", "CHDO", "CHKC", "CHKO", "CHKV", "CLAS", "DCLS", "DDLS", "DDLX",
    "DEVC", "DOMA", "DRTY", "DTEB", "DTEL", "EEEC", "ENQU", "EVTB", "FUGR", "G4BA", "HTTP", "INTF",
    "MSAG", "NROB", "NSPC", "SAJC", "SAJT", "SCO1", "SCO2", "SCO3", "SIA1", "SIA2", "SIA3", "SIA5",
    "SIA6", "SIA7", "SKTD", "SMBC", "SRVB", "SRVD", "SUSH", "SUSO", "TABL", "TOBJ", "TTYP", "UIAD",
    "XSLT",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CloudTypes {}

impl Rule for CloudTypes {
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
        if !cx.settings.cloud {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let object_type = registry.object(object).object_type.as_str();
        if !CLOUD.contains(&object_type) {
            cx.report(Span::empty(0), format!("Object type {object_type} not supported in cloud"));
        }
    }
}

declare_rule!(CloudTypes);
