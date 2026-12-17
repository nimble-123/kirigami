//! `object_naming`: patterns for object names, per object type.

use crate::naming::{self, PatternKind, Patterns};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

static META: Meta = Meta {
    id: "object_naming",
    title: "Object naming conventions",
    group: Group::Naming,
    tags: &[],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for object names. Every object \
                  type abaplint knows has its own option, named by the type in lower case (`clas`, `intf`, `prog` …); \
                  as soon as one type has an option, types without one are not checked; without any, abaplint's \
                  defaults apply. Findings are reported in the object's metadata file (`.xml`) where it has one.",
    bad_example: "A report named `ZHELLO` with option `prog = \"^ZR_\"`.",
    good_example: "A report named `ZR_HELLO`.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "clas", description: "The pattern for global classes (default `^ZC(L|X)`)." },
        OptionDoc { name: "intf", description: "The pattern for global interfaces (default `^ZIF`)." },
        OptionDoc { name: "enqu", description: "The pattern for lock objects (default `^EZ`)." },
        OptionDoc {
            name: "prog, fugr, tabl, ttyp, dtel, doma, msag, tran, auth, pinf, idoc, xslt, ssfo, ssst, shlp, sxci, enhs, enho, cmod, form, sfpf, sfpi, aqqu, aqsg, aqbg, suso, sucu, wdya, wdyn",
            description: "The patterns for these object types (default `^Z`).",
        },
        OptionDoc {
            name: "<type>",
            description: "The pattern for any other object type abaplint knows, named in lower case, such as \
                          `ddls`, `dcls`, `ddlx`, `bdef`, `srvd`, `srvb`, `devc`, `view`, `type`, `chdo` or `aplo` (no default).",
        },
    ],
};

/// Every object type abaplint knows (2.120.146), in lower case. Each one
/// takes a pattern; abaplint ignores options for other types.
pub const OBJECT_TYPES: &[&str] = &[
    "acid", "apis", "aplo", "aqbg", "aqqu", "aqsg", "area", "asfc", "auth", "avar", "avas", "bdef",
    "bobf", "cdbo", "char", "chdo", "chkc", "chko", "chkv", "clas", "cmod", "cus0", "cus1", "cus2",
    "dcls", "ddls", "ddlx", "devc", "dial", "doct", "docv", "doma", "drty", "dsfi", "dsys", "dteb",
    "dtel", "ecat", "ecsd", "ectc", "ectd", "eeec", "enhc", "enho", "enhs", "enqu", "ensc", "evtb",
    "fdt0", "form", "fugr", "g4ba", "http", "iamu", "iarp", "iasp", "iatu", "idoc", "iext", "intf",
    "iobj", "iwmo", "iwom", "iwpr", "iwsg", "iwsv", "iwvb", "jobd", "msag", "nrob", "nspc", "oa2p",
    "odso", "para", "pdts", "pers", "pinf", "prog", "sajc", "sajt", "samc", "sapc", "sco1", "sco2",
    "sco3", "scp1", "scvi", "sfbf", "sfbs", "sfpf", "sfpi", "sfsw", "shi3", "shi5", "shi8", "shlp",
    "shma", "sia1", "sia2", "sia3", "sia5", "sia6", "sia7", "sicf", "sktd", "smbc", "smim", "smtg",
    "sobj", "sots", "splo", "sppf", "sprx", "srfc", "srvb", "srvd", "ssfo", "ssst", "stvi", "styl",
    "sucu", "susc", "sush", "suso", "sxci", "sxsd", "tabl", "tobj", "tran", "ttyp", "type", "ueno",
    "uiad", "vcls", "view", "w3ht", "w3mi", "wapa", "wdca", "wdcc", "wdya", "wdyn", "webi", "xinx",
    "xslt", "zn00", "zn01", "zn02", "zn03", "zn04", "zn05", "zn06", "zn07", "zn08", "zn09", "zn10",
    "zn11", "zn12", "zn13", "zn14", "zn15", "zn16", "zn17", "zn18", "zn19", "zn20", "zn21", "zn22",
];

/// abaplint's defaults, used when no type is configured; other object types
/// are not checked.
const DEFAULTS: &[(&str, &str)] = &[
    ("clas", "^ZC(L|X)"),
    ("intf", "^ZIF"),
    ("prog", "^Z"),
    ("fugr", "^Z"),
    ("tabl", "^Z"),
    ("ttyp", "^Z"),
    ("dtel", "^Z"),
    ("doma", "^Z"),
    ("msag", "^Z"),
    ("tran", "^Z"),
    ("enqu", "^EZ"),
    ("auth", "^Z"),
    ("pinf", "^Z"),
    ("idoc", "^Z"),
    ("xslt", "^Z"),
    ("ssfo", "^Z"),
    ("ssst", "^Z"),
    ("shlp", "^Z"),
    ("sxci", "^Z"),
    ("enhs", "^Z"),
    ("enho", "^Z"),
    ("cmod", "^Z"),
    ("form", "^Z"),
    ("sfpf", "^Z"),
    ("sfpi", "^Z"),
    ("aqqu", "^Z"),
    ("aqsg", "^Z"),
    ("aqbg", "^Z"),
    ("suso", "^Z"),
    ("sucu", "^Z"),
    ("wdya", "^Z"),
    ("wdyn", "^Z"),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjectNaming {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    /// Patterns per object type in lower case; without any, the defaults.
    #[serde(flatten)]
    pub patterns: BTreeMap<String, String>,
    #[serde(skip)]
    compiled: Compiled,
    #[serde(skip)]
    ignored: Patterns,
}

#[derive(Debug, Default)]
struct Compiled(OnceLock<BTreeMap<String, (String, Option<Regex>)>>);

impl Clone for Compiled {
    fn clone(&self) -> Compiled {
        Compiled::default()
    }
}

impl ObjectNaming {
    fn patterns(&self) -> &BTreeMap<String, (String, Option<Regex>)> {
        self.compiled.0.get_or_init(|| {
            // as in abaplint: the defaults apply only when no type is configured
            let all: BTreeMap<String, String> = if self.patterns.is_empty() {
                DEFAULTS.iter().map(|(t, p)| (t.to_string(), p.to_string())).collect()
            } else {
                self.patterns.iter().map(|(t, p)| (t.to_ascii_lowercase(), p.clone())).collect()
            };
            all.into_iter()
                .map(|(t, p)| {
                    let regex = RegexBuilder::new(&p).case_insensitive(true).build().ok();
                    (t, (p, regex))
                })
                .collect()
        })
    }
}

impl Rule for ObjectNaming {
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
        // abaplint reports on the object's first file, which is its metadata
        // where it has one
        let anchor = registry.main_xml(object).or_else(|| registry.first_file(object));
        if anchor != Some(cx.file.id) {
            return;
        }
        let obj = registry.object(object);
        let Some((source, regex)) = self.patterns().get(&obj.object_type.to_ascii_lowercase()) else {
            return;
        };
        let ignored = self.ignored.get(&self.ignore_patterns);
        if naming::violates(&obj.name, regex.as_ref(), self.pattern_kind, &self.ignore_names, ignored) {
            cx.report(Span::empty(0), naming::message("Object name", self.pattern_kind, source, &obj.name));
        }
    }
}

declare_rule!(ObjectNaming);
