//! `allowed_object_naming`: object names within the limits of their type.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::xml;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "allowed_object_naming",
    title: "Allowed object naming",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Checks the length and characters of object names and whether the object \
                  type allows a namespace, as the SAP system does.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AllowedObjectNaming {}

static DEFAULT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\d<> ]+$").expect("valid"));
static TABL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((/[A-Z_\d]{3,8}/)|[a-zA-Z0-9]{3}|CI_)\w+$").expect("valid"));
static CUSTOM: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    NAMING
        .iter()
        .filter_map(|(t, _, _, r)| r.map(|r| (*t, Regex::new(r).expect("valid"))))
        .collect()
});

/// Allowed names per object type, as in abaplint 2.120.146: maximum length,
/// whether a namespace is allowed and a pattern other than the default.
pub(crate) const NAMING: &[(&str, usize, bool, Option<&str>)] = &[
    ("ACID", 30, true, None),
    ("APIS", 200, true, None),
    ("APLO", 200, true, None),
    ("AQBG", 200, true, None),
    ("AQQU", 60, true, None),
    ("AQSG", 60, true, None),
    ("AREA", 30, true, None),
    ("ASFC", 30, true, None),
    ("AUTH", 30, true, None),
    ("AVAR", 30, true, None),
    ("AVAS", 32, true, None),
    ("BDEF", 30, true, None),
    ("BOBF", 30, true, None),
    ("CDBO", 32, true, None),
    ("CHAR", 30, true, None),
    ("CHDO", 15, true, None),
    ("CHKC", 30, true, None),
    ("CHKO", 30, true, None),
    ("CHKV", 30, true, None),
    ("CLAS", 30, true, None),
    ("CMOD", 30, true, None),
    ("CUS0", 20, true, None),
    ("CUS1", 20, true, None),
    ("CUS2", 20, true, None),
    ("DCLS", 40, true, None),
    ("DDLS", 40, true, None),
    ("DDLX", 40, true, None),
    ("DEVC", 30, true, None),
    ("DIAL", 30, true, None),
    ("DOCT", 30, true, None),
    ("DOCV", 30, true, None),
    ("DOMA", 30, true, None),
    ("DRTY", 30, true, None),
    ("DSFI", 30, true, None),
    ("DSYS", 40, true, None),
    ("DTEB", 30, true, None),
    ("DTEL", 30, true, None),
    ("ECAT", 30, true, None),
    ("ECSD", 30, true, None),
    ("ECTC", 30, true, None),
    ("ECTD", 30, true, None),
    ("EEEC", 200, true, None),
    ("ENHC", 30, true, None),
    ("ENHO", 30, true, None),
    ("ENHS", 30, true, None),
    ("ENQU", 16, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?E[A-Z0-9_]+$")),
    ("ENSC", 30, true, None),
    ("EVTB", 40, true, None),
    ("FDT0", 30, true, None),
    ("FORM", 20, true, None),
    ("FUGR", 26, true, None),
    ("G4BA", 32, true, None),
    ("HTTP", 200, true, None),
    ("IAMU", 100, true, None),
    ("IARP", 100, true, None),
    ("IASP", 30, true, None),
    ("IATU", 100, true, None),
    ("IDOC", 30, true, None),
    ("IEXT", 30, false, None),
    ("INTF", 30, true, None),
    ("IOBJ", 30, true, None),
    ("IWMO", 36, true, None),
    ("IWOM", 40, true, None),
    ("IWPR", 30, true, None),
    ("IWSG", 40, true, None),
    ("IWSV", 39, true, None),
    ("IWVB", 36, true, None),
    ("JOBD", 32, true, None),
    ("MSAG", 20, true, None),
    ("NROB", 10, true, None),
    ("NSPC", 10, true, Some(r"(?i)^/[A-Z_\d]{3,8}/$")),
    ("OA2P", 30, true, None),
    ("ODSO", 200, true, None),
    ("PARA", 20, true, None),
    ("PDTS", 30, true, None),
    ("PERS", 30, true, None),
    ("PINF", 30, true, None),
    ("PROG", 40, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\d<> =]+$")),
    ("SAJC", 30, true, None),
    ("SAJT", 30, true, None),
    ("SAMC", 30, true, None),
    ("SAPC", 30, true, None),
    ("SCO1", 30, true, None),
    ("SCO2", 200, true, None),
    ("SCO3", 200, true, None),
    ("SCP1", 32, true, None),
    ("SCVI", 30, true, Some(r"(?i)^[A-Z_\d<> #/]+$")),
    ("SFBF", 30, true, None),
    ("SFBS", 30, true, None),
    ("SFPF", 30, true, None),
    ("SFPI", 30, true, None),
    ("SFSW", 30, true, None),
    ("SHI3", 32, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\d<> -]+$")),
    ("SHI5", 15, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\d<> -]+$")),
    ("SHI8", 20, true, None),
    ("SHLP", 30, true, None),
    ("SHMA", 30, true, None),
    ("SIA1", 200, true, None),
    ("SIA2", 200, true, None),
    ("SIA3", 100, true, None),
    ("SIA5", 200, true, None),
    ("SIA6", 200, true, None),
    ("SIA7", 200, true, None),
    ("SICF", 100, true, None),
    ("SKTD", 60, true, None),
    ("SMBC", 60, true, None),
    ("SMIM", 32, false, None),
    ("SMTG", 60, true, None),
    ("SOBJ", 200, true, None),
    ("SOTS", 30, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\-\d<> ]+$")),
    ("SPLO", 30, true, None),
    ("SPPF", 30, true, None),
    ("SPRX", 34, true, None),
    ("SRFC", 30, true, None),
    ("SRVB", 30, true, None),
    ("SRVD", 30, true, None),
    ("SSFO", 30, true, None),
    ("SSST", 30, true, None),
    ("STVI", 30, true, None),
    ("STYL", 30, true, None),
    ("SUCU", 40, true, None),
    ("SUSC", 4, false, None),
    ("SUSH", 32, true, None),
    ("SUSO", 10, true, None),
    ("SXCI", 20, true, None),
    ("SXSD", 30, true, None),
    ("TOBJ", 31, true, None),
    ("TRAN", 20, true, Some(r"(?i)^(/[A-Z_\d]{3,8}/)?[A-Z_\d<> +]+$")),
    ("TTYP", 30, true, None),
    ("TYPE", 5, false, None),
    ("UENO", 200, true, None),
    ("UIAD", 60, true, None),
    ("VCLS", 30, true, None),
    ("VIEW", 16, true, None),
    ("W3HT", 30, true, None),
    ("W3MI", 40, true, Some(r"(?i)^[A-Z_\-\d/<> ]+$")),
    ("WAPA", 30, true, None),
    ("WDCA", 34, true, None),
    ("WDCC", 34, true, None),
    ("WDYA", 30, true, None),
    ("WDYN", 30, true, None),
    ("WEBI", 30, true, None),
    ("XINX", 33, true, None),
    ("XSLT", 40, true, None),
    ("ZN00", 30, true, None),
    ("ZN01", 30, true, None),
    ("ZN02", 100, true, Some(r"(?i).*")),
    ("ZN03", 30, true, None),
    ("ZN04", 30, true, None),
    ("ZN05", 30, true, None),
    ("ZN06", 30, true, None),
    ("ZN07", 30, true, None),
    ("ZN08", 30, true, None),
    ("ZN09", 30, true, None),
    ("ZN10", 30, true, None),
    ("ZN11", 30, true, None),
    ("ZN12", 30, true, None),
    ("ZN13", 30, true, None),
    ("ZN14", 30, true, None),
    ("ZN15", 30, true, None),
    ("ZN16", 30, true, None),
    ("ZN17", 30, true, None),
    ("ZN18", 30, true, None),
    ("ZN19", 30, true, None),
    ("ZN20", 30, true, None),
    ("ZN21", 30, true, None),
    ("ZN22", 30, true, None),
];

impl Rule for AllowedObjectNaming {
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
        if registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let obj = registry.object(object);
        let name = obj.name.as_str();
        let (max, namespace, pattern): (usize, bool, &Regex) = if obj.object_type == "TABL" {
            let transparent = xml::element(cx.text(), "TABCLASS").is_some_and(|c| c.trim() == "TRANSP");
            (if transparent { 16 } else { 30 }, true, &TABL)
        } else {
            let Some(&(t, max, namespace, custom)) =
                NAMING.iter().find(|(t, ..)| *t == obj.object_type)
            else {
                return;
            };
            let pattern = match custom {
                Some(_) => CUSTOM.iter().find(|(c, _)| *c == t).map(|(_, r)| r).expect("compiled"),
                None => &DEFAULT,
            };
            (max, namespace, pattern)
        };
        let message = if name.encode_utf16().count() > max {
            format!("Name exceeds max length, allowed is {max}")
        } else if !namespace && name.contains('/') {
            "Namespace not allowed for object type".to_string()
        } else if !pattern.is_match(name) {
            if obj.object_type == "TABL" || NAMING.iter().any(|(t, _, _, r)| *t == obj.object_type && r.is_some()) {
                format!("Name not allowed, expected to match {}", js_pattern(pattern.as_str()))
            } else {
                "Name not allowed".to_string()
            }
        } else {
            return;
        };
        cx.report(Span::empty(0), message);
    }
}

/// The pattern as abaplint prints it (JavaScript `RegExp.toString`).
fn js_pattern(p: &str) -> String {
    let (body, flags) = match p.strip_prefix("(?i)") {
        Some(b) => (b, "i"),
        None => (p, ""),
    };
    format!("/{}/{flags}", body.replace('/', "\\/"))
}

declare_rule!(AllowedObjectNaming);
