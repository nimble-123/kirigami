//! `xml_consistency`: the main XML file of an object is well-formed and
//! consistent with the object.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Source, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_semantic::xml::{self, Element};
use kirigami_semantic::{FileInfo, Language, Registry};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "xml_consistency",
    title: "XML consistency",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks the main XML file of an object: it is well-formed; classes and \
                  interfaces are named as the object, carry no fields that abapGit clears, \
                  no duplicate descriptions and documentation lines of at most 72 characters, \
                  and their ABAP Doc shorttext equals the description; texts and translations \
                  fit their maximum length; data elements have their text lengths; tables have \
                  reference fields for quantities, the internal type abapGit writes, no reserved \
                  field names and, if transparent, delivery class and size category; lock \
                  parameters have at most 16 characters; packages are named `package.devc.xml`.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "text_and_translation_length_severity",
            description: "Severity of the text length findings; the rule's severity if not set.",
        },
        OptionDoc {
            name: "data_element_severity",
            description: "Severity of the missing data element fields; the rule's severity if \
                          not set.",
        },
        OptionDoc {
            name: "transparent_table_severity",
            description: "Severity of a missing delivery class or size category; the rule's \
                          severity if not set.",
        },
    ],
};

/// A severity as abaplint writes it (`Error`) or as kirigami does (`error`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[serde(alias = "Error")]
    Error,
    #[serde(alias = "Warning")]
    Warning,
    #[serde(alias = "Info")]
    Info,
}

impl Level {
    fn severity(self) -> Severity {
        match self {
            Level::Error => Severity::Error,
            Level::Warning => Severity::Warning,
            Level::Info => Severity::Info,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct XmlConsistency {
    pub text_and_translation_length_severity: Option<Level>,
    pub data_element_severity: Option<Level>,
    pub transparent_table_severity: Option<Level>,
}

static ATTRIBUTES: LazyLock<[(&str, Regex); 2]> = LazyLock::new(|| {
    [
        ("version", Regex::new(r#"<abapGit\b[^>]*\bversion="([^"]+)""#).expect("valid")),
        (
            "serializer_version",
            Regex::new(r#"<abapGit\b[^>]*\bserializer_version="([^"]+)""#).expect("valid"),
        ),
    ]
});
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^v\d\.\d\.\d$").expect("valid"));
static TDLINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<TDLINE>([^<]*)</TDLINE>").expect("valid"));
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([A-Z0-9_]+)[\s/>]").expect("valid"));
static PARAGRAPH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<p\s([^>]*)>(.*?)</p>").expect("valid"));
static SHORTTEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)class\s*=\s*"shorttext\s+synchronized""#).expect("valid"));
static LANG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)lang\s*=\s*"([^"]*)""#).expect("valid"));
static PUBLIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\sPUBLIC\b").expect("valid"));

const CLEARED_INTERFACE: &[&str] = &[
    "UUID", "AUTHOR", "CREATEDON", "CHANGEDBY", "CHANGEDON", "CHGDANYBY", "CHGDANYON", "R3RELEASE",
    "VERSION",
];
const CLEARED_CLASS: &[&str] = &["CLSFINAL", "CLSABSTRCT", "EXPOSURE"];

/// The description lists of classes and interfaces with their keys; abapGit
/// inserts them with `INSERT … FROM TABLE`, a duplicate key fails.
const DESCRIPTIONS: &[(&str, &str, &[&str])] = &[
    ("DESCRIPTIONS", "SEOCOMPOTX", &["CMPNAME", "LANGU"]),
    ("DESCRIPTIONS_SUB", "SEOSUBCOTX", &["CMPNAME", "SCONAME", "LANGU"]),
    ("DESCRIPTIONS_CLASS", "SEOCLASSTX", &["LANGU"]),
];

/// The ISO language of an ABAP Doc `lang` attribute and the SAP language.
const LANGUAGES: &[(&str, &str)] = &[
    ("en", "E"),
    ("de", "D"),
    ("fr", "F"),
    ("es", "S"),
    ("it", "I"),
    ("ja", "J"),
    ("nl", "N"),
    ("pt", "P"),
    ("ru", "R"),
    ("zh", "1"),
];

/// The `INTTYPE` abapGit writes for a built-in `DATATYPE`.
const INT_TYPES: &[(&str, &str)] = &[
    ("CHAR", "C"),
    ("CLNT", "C"),
    ("CUKY", "C"),
    ("LANG", "C"),
    ("DATS", "D"),
    ("TIMS", "T"),
    ("INT4", "X"),
    ("RAW", "X"),
    ("DEC", "P"),
    ("CURR", "P"),
    ("STRG", "g"),
    ("SSTR", "g"),
    ("RSTR", "y"),
];

/// Field names a transparent table must not use.
const RESERVED: &[&str] = &["ZONE", "HANDLER", "SECTION", "PARAMETER", "DAY", "HOUR"];

/// Which of the options decides the severity of a finding.
#[derive(Clone, Copy)]
enum Kind {
    Plain,
    Length,
    DataElement,
    Table,
}

struct Out {
    findings: Vec<(u32, String, Kind)>,
}

impl Out {
    fn push(&mut self, message: String, kind: Kind) {
        self.findings.push((1, message, kind));
    }

    /// The length check of a text against a maximum as abaplint's
    /// `parseInt` reads it.
    fn length(&mut self, field: &str, text: Option<&str>, max: Option<i64>, lang: Option<&str>) {
        let (Some(text), Some(max)) = (text, max) else { return };
        let actual = js_len(text);
        if actual as i64 > max {
            let prefix = lang.filter(|l| !l.is_empty()).map(|l| format!("[{l}] ")).unwrap_or_default();
            self.push(
                format!(
                    "{prefix}{field} \"{text}\" exceeds maximum length of {max} characters (actual: {actual})"
                ),
                Kind::Length,
            );
        }
    }
}

/// The length of a string as JavaScript counts it.
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `parseInt` of JavaScript, for the numbers of the metadata.
fn parse_int(s: Option<&str>) -> Option<i64> {
    let s = s?.trim_start();
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse::<i64>().ok().map(|n| sign * n)
}

impl Rule for XmlConsistency {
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
        if !name.is_main() {
            return;
        }
        if name.language.is_abap() {
            if matches!(name.object_type.as_str(), "CLAS" | "INTF") {
                shorttext(cx);
            }
            return;
        }
        if name.language != Language::Xml {
            return;
        }
        let mut out = Out {
            findings: Vec::new(),
        };
        check_xml(cx, &mut out);
        for (row, message, kind) in out.findings {
            let at = row_start(cx, row);
            cx.report(Span::empty(at), message);
            let level = match kind {
                Kind::Plain => None,
                Kind::Length => self.text_and_translation_length_severity,
                Kind::DataElement => self.data_element_severity,
                Kind::Table => self.transparent_table_severity,
            };
            if let Some(level) = level {
                cx.set_last_severity(level.severity());
            }
        }
    }
}

fn row_start(cx: &Context<'_>, row: u32) -> u32 {
    let line = (row as usize).saturating_sub(1);
    if line < cx.file.lines.line_count() {
        cx.file.lines.line_range(line).start as u32
    } else {
        0
    }
}

fn check_xml(cx: &Context<'_>, out: &mut Out) {
    let Some(name) = cx.file.name else { return };
    let text = cx.text();
    let doc = match xml::parse(text) {
        Ok(doc) => doc,
        Err(e) => {
            out.push(format!("XML parser error: {e}"), Kind::Plain);
            return;
        }
    };
    for (attribute, regex) in ATTRIBUTES.iter() {
        if let Some(value) = regex.captures(text).and_then(|c| c.get(1))
            && !VERSION.is_match(value.as_str())
        {
            out.push(format!("Unexpected abapGit {attribute} \"{}\"", value.as_str()), Kind::Plain);
        }
    }
    let values = (doc.name == "abapGit")
        .then(|| doc.at(&["asx:abap", "asx:values"]))
        .flatten();
    let registry = cx.registry;
    let object = registry.object_of(cx.file.id);
    let object_name = name.object_name.as_str();
    match name.object_type.as_str() {
        "CLAS" => {
            let vseo = values.and_then(|v| v.child("VSEOCLASS"));
            match vseo {
                None => out.push("Name undefined in XML".into(), Kind::Plain),
                Some(vseo) => {
                    let xml_name = vseo.value("CLSNAME").unwrap_or("");
                    if js_len(vseo.value("DESCRIPT").unwrap_or("")) > 60 {
                        out.push("Description too long".into(), Kind::Plain);
                    } else if xml_name != object_name {
                        out.push("Name in XML does not match object".into(), Kind::Plain);
                    } else if main_abap(registry, object)
                        .is_some_and(|i| !i.syntax_errors && i.class(object_name).is_none())
                    {
                        out.push("Class matching XML name not found in ABAP file".into(), Kind::Plain);
                    }
                }
            }
            cleared(text, "VSEOCLASS", &[CLEARED_INTERFACE, CLEARED_CLASS].concat(), out);
            duplicates(text, values, out);
            documentation(text, out);
        }
        "INTF" => {
            match values {
                None => out.push("Name undefined in XML".into(), Kind::Plain),
                Some(values) => {
                    let vseo = values.child("VSEOINTERF");
                    let xml_name = vseo.and_then(|v| v.value("CLSNAME")).unwrap_or("");
                    let description = vseo.and_then(|v| v.value("DESCRIPT")).unwrap_or("");
                    if js_len(description) > 60 {
                        out.push("Description too long".into(), Kind::Plain);
                    } else if xml_name != object_name {
                        out.push("Name in XML does not match object".into(), Kind::Plain);
                    } else if main_abap(registry, object).is_some_and(|i| {
                        !i.syntax_errors
                            && !i.interfaces.is_empty()
                            && i.interface(object_name).is_none()
                    }) {
                        out.push(
                            "Interface matching XML name not found in ABAP file".into(),
                            Kind::Plain,
                        );
                    }
                }
            }
            cleared(text, "VSEOINTERF", CLEARED_INTERFACE, out);
            duplicates(text, values, out);
            documentation(text, out);
        }
        "DTEL" => {
            let json = object.is_some_and(|o| {
                registry
                    .files_of(o)
                    .any(|(f, _)| registry.name_of(f).is_some_and(|n| n.language == Language::Json))
            });
            if !json && let Some(values) = values {
                data_element(values, out);
            }
        }
        "DOMA" => {
            if let Some(values) = values {
                domain(values, out);
            }
        }
        "TRAN" => {
            if let Some(values) = values {
                let tstct = values.child("TSTCT");
                out.length("TTEXT", tstct.and_then(|t| t.value("TTEXT")), Some(36), None);
                for item in values.child("I18N_TPOOL").into_iter().flat_map(|i| i.all("TSTCT")) {
                    out.length("TTEXT", item.value("TTEXT"), Some(36), item.value("SPRSL"));
                }
            }
        }
        "MSAG" => {
            if let Some(t100) = values.and_then(|v| v.child("T100")) {
                for msg in t100.all("T100") {
                    let number = msg.value("MSGNR").unwrap_or("undefined");
                    let text = xml::unescape(msg.value("TEXT").unwrap_or(""));
                    out.length(&format!("TEXT[{number}]"), Some(&text), Some(73), None);
                }
                if let Some(texts) = values.and_then(|v| v.child("T100_TEXTS")) {
                    for item in texts.all("item") {
                        let number = item.value("MSGNR").unwrap_or("undefined");
                        let text = xml::unescape(item.value("TEXT").unwrap_or(""));
                        out.length(&format!("TEXT[{number}]"), Some(&text), Some(73), item.value("SPRSL"));
                    }
                }
            }
        }
        "TABL" => {
            if let Some(values) = values {
                table(values, out);
            }
        }
        "ENQU" => {
            let parameters = values.and_then(|v| v.child("DD27P_TABLE"));
            for p in parameters.into_iter().flat_map(|p| p.all("DD27P")) {
                let Some(field) = p.value("VIEWFIELD") else { continue };
                let n = js_len(field);
                if n > 16 {
                    out.push(
                        format!(
                            "Lock parameter {field} exceeds maximum length of 16 characters (actual: {n})"
                        ),
                        Kind::Plain,
                    );
                }
            }
        }
        "DEVC" if object_name != "PACKAGE" => out.push(
            format!(
                "DEVC file must be named \"package.devc.xml\", found \"{}.devc.xml\"",
                object_name.to_lowercase()
            ),
            Kind::Plain,
        ),
        _ => {}
    }
    if matches!(name.object_type.as_str(), "CLAS" | "INTF" | "PROG" | "FUGR" | "TYPE")
        && let Some(values) = values
    {
        text_pool(values, out);
    }
}

/// The info of the main ABAP file of the object.
fn main_abap(registry: &Registry, object: Option<kirigami_semantic::ObjectId>) -> Option<&FileInfo> {
    registry.files_of(object?).find_map(|(f, info)| {
        registry
            .name_of(f)
            .filter(|n| n.language.is_abap() && n.is_main())
            .map(|_| info)
    })
}

/// Fields abapGit clears before it writes the XML: any of them shows as a
/// change after every pull.
fn cleared(text: &str, structure: &str, fields: &[&str], out: &mut Out) {
    let open = format!("<{structure}>");
    let Some(start) = text.find(&open) else { return };
    let Some(end) = text[start..].find(&format!("</{structure}>")).map(|e| start + e) else {
        return;
    };
    let from = start + structure.len() + 2;
    let mut present = Vec::new();
    let mut at = from;
    while let Some(m) = TAG.captures_at(text, at) {
        let whole = m.get(0).expect("match");
        if whole.start() >= end {
            break;
        }
        present.push(m.get(1).expect("group").as_str());
        at = whole.end();
    }
    for field in fields {
        if present.contains(field) {
            out.push(
                format!("Field {field} in {structure} is cleared by abapGit and should not be in the XML"),
                Kind::Plain,
            );
        }
    }
}

fn duplicates(text: &str, values: Option<&Element>, out: &mut Out) {
    let Some(values) = values.filter(|_| text.contains("<DESCRIPTIONS")) else {
        return;
    };
    for (list, row, keys) in DESCRIPTIONS {
        let mut seen: Vec<String> = Vec::new();
        let mut reported: Vec<String> = Vec::new();
        for r in values.child(list).into_iter().flat_map(|l| l.all(row)) {
            let mut key_values: Vec<String> = keys
                .iter()
                .map(|k| r.value(k).unwrap_or("").trim().to_string())
                .collect();
            let key = key_values.join("|");
            if !seen.contains(&key) {
                seen.push(key);
                continue;
            }
            if reported.contains(&key) {
                continue;
            }
            reported.push(key);
            let language = format!("language {}", key_values.pop().unwrap_or_default());
            let subject = if key_values.is_empty() {
                language
            } else {
                format!("{} ({language})", key_values.join(" / "))
            };
            out.push(format!("Duplicate description in {list} for {subject}"), Kind::Plain);
        }
    }
}

fn documentation(text: &str, out: &mut Out) {
    for m in TDLINE.captures_iter(text) {
        let line = xml::unescape(m.get(1).expect("group").as_str());
        let n = js_len(&line);
        if n > 72 {
            let start = m.get(0).expect("match").start();
            let row = text[..start].matches('\n').count() as u32 + 1;
            out.findings.push((
                row,
                format!("Documentation line exceeds maximum length of 72 characters (actual: {n}), \"{line}\""),
                Kind::Length,
            ));
        }
    }
}

fn data_element(values: &Element, out: &mut Out) {
    let dd04v = values.child("DD04V");
    let get = |f: &str| dd04v.and_then(|d| d.value(f));
    let texts = [
        ("SCRTEXT_S", "SCRLEN1"),
        ("SCRTEXT_M", "SCRLEN2"),
        ("SCRTEXT_L", "SCRLEN3"),
        ("REPTEXT", "HEADLEN"),
    ];
    let mut labels = false;
    for (text, length) in texts {
        if get(text).is_some() {
            labels = true;
            if get(length).is_none_or(str::is_empty) {
                out.push(format!("Missing required field {length} in DD04V"), Kind::DataElement);
            }
        }
    }
    if labels && get("DTELMASTER").is_none_or(str::is_empty) {
        out.push("Missing required field DTELMASTER in DD04V".into(), Kind::DataElement);
    }
    out.length("DDTEXT", get("DDTEXT"), Some(60), None);
    for (text, length) in texts {
        out.length(text, get(text), parse_int(get(length)), None);
    }
    for item in values.child("DD04_TEXTS").into_iter().flat_map(|t| t.all("item")) {
        let lang = item.value("DDLANGUAGE");
        out.length("DDTEXT", item.value("DDTEXT"), Some(60), lang);
        for (text, length) in texts {
            out.length(text, item.value(text), parse_int(get(length)), lang);
        }
    }
}

fn domain(values: &Element, out: &mut Out) {
    out.length("DDTEXT", values.child("DD01V").and_then(|d| d.value("DDTEXT")), Some(60), None);
    for v in values.child("DD07V_TAB").into_iter().flat_map(|t| t.all("DD07V")) {
        out.length("DDTEXT", v.value("DDTEXT"), Some(60), v.value("DDLANGUAGE"));
    }
    for v in values.child("DD07_TEXTS").into_iter().flat_map(|t| t.all("item")) {
        out.length("DDTEXT", v.value("DDTEXT"), Some(60), v.value("DDLANGUAGE"));
    }
}

fn table(values: &Element, out: &mut Out) {
    let fields: Vec<&Element> = values
        .child("DD03P_TABLE")
        .into_iter()
        .flat_map(|t| t.all("DD03P"))
        .filter(|f| f.value("FIELDNAME").is_some())
        .collect();
    for f in &fields {
        let name = f.value("FIELDNAME").unwrap_or("");
        let datatype = f.value("DATATYPE");
        let blank = |k: &str| f.value(k).is_none_or(|v| v.trim().is_empty());
        if datatype == Some("QUAN") && (blank("REFTABLE") || blank("REFFIELD")) {
            out.push(format!("QUAN field {name} must have REFTABLE and REFFIELD set"), Kind::Plain);
        }
        let expected = datatype.and_then(|d| INT_TYPES.iter().find(|(t, _)| *t == d)).map(|(_, i)| *i);
        if let (Some(expected), Some(inttype)) = (expected, f.value("INTTYPE"))
            && inttype != expected
        {
            out.push(
                format!(
                    "Field {name}: INTTYPE \"{inttype}\" does not match DATATYPE {}, abapGit serializes \"{expected}\"",
                    datatype.unwrap_or("")
                ),
                Kind::Plain,
            );
        }
    }
    let dd02v = values.child("DD02V");
    if dd02v.and_then(|d| d.value("TABCLASS")) == Some("TRANSP") {
        for f in &fields {
            let name = f.value("FIELDNAME").unwrap_or("");
            if RESERVED.contains(&name.to_uppercase().as_str()) {
                out.push(format!("Table field name \"{name}\" is reserved"), Kind::Plain);
            }
        }
        if dd02v.and_then(|d| d.value("CONTFLAG")).is_none_or(|v| v.trim().is_empty()) {
            out.push(
                "Transparent table must have delivery class(CONTFLAG in DD02V) set".into(),
                Kind::Table,
            );
        }
        let tabkat = values.child("DD09L").and_then(|d| d.value("TABKAT"));
        if tabkat.is_none_or(|v| v.trim().is_empty()) {
            out.push("Transparent table must have size category(TABKAT in DD09L) set".into(), Kind::Table);
        }
    }
}

/// The text elements and their translations; a later entry with the same
/// key wins, as in abaplint.
fn text_pool(values: &Element, out: &mut Out) {
    type Entries = Vec<(String, String, Option<i64>)>;
    fn put(entries: &mut Entries, key: String, entry: String, max: Option<i64>) {
        match entries.iter_mut().find(|(k, ..)| *k == key) {
            Some(e) => *e = (key, entry, max),
            None => entries.push((key, entry, max)),
        }
    }
    let mut groups: Vec<(String, Entries)> = Vec::new();
    for t in values.child("TPOOL").into_iter().flat_map(|p| p.all("item")) {
        let Some(id) = t.value("ID").map(str::to_uppercase) else { continue };
        let key = t.value("KEY");
        if id != "R" && t.child("KEY").is_none() {
            continue;
        }
        let Some(key) = (if t.child("KEY").is_some() { key } else { t.value("ID") }) else {
            continue;
        };
        let entry = t.value("ENTRY").map(xml::unescape).unwrap_or_default();
        let max = parse_int(t.value("LENGTH"));
        let index = match groups.iter().position(|(g, _)| *g == id) {
            Some(i) => i,
            None => {
                groups.push((id, Vec::new()));
                groups.len() - 1
            }
        };
        put(&mut groups[index].1, key.to_uppercase(), entry, max);
    }
    let mut merged: Entries = Vec::new();
    for (_, entries) in groups {
        for (k, e, m) in entries {
            put(&mut merged, k, e, m);
        }
    }
    for (key, entry, max) in &merged {
        out.length(&format!("ENTRY[{key}]"), Some(entry), *max, None);
    }
    for lang in values.child("I18N_TPOOL").into_iter().flat_map(|p| p.all("item")) {
        let mut entries: Entries = Vec::new();
        for item in lang.child("TEXTPOOL").into_iter().flat_map(|p| p.all("item")) {
            let key = if item.child("KEY").is_some() {
                item.value("KEY")
            } else {
                item.value("ID")
            };
            let Some(key) = key else { continue };
            let entry = xml::unescape(item.value("ENTRY").unwrap_or(""));
            put(&mut entries, key.to_uppercase(), entry, parse_int(item.value("LENGTH")));
        }
        let language = lang.value("LANGUAGE");
        for (key, entry, max) in &entries {
            out.length(&format!("ENTRY[{key}]"), Some(entry), *max, Some(language.unwrap_or("undefined")));
        }
    }
}

/// The ABAP Doc shorttext in front of the global class or interface must
/// equal the description of the XML: activation writes it there.
fn shorttext(cx: &mut Context<'_>) {
    let Source::Abap(parse) = cx.file.source else { return };
    let registry = cx.registry;
    let Some(object) = registry.object_of(cx.file.id) else { return };
    let Some(xml_info) = registry.files_of(object).find_map(|(f, info)| {
        registry
            .name_of(f)
            .filter(|n| n.language == Language::Xml && n.is_main())
            .map(|_| info)
    }) else {
        return;
    };
    let description = xml::unescape(xml_info.description.as_deref().unwrap_or("")).trim().to_string();
    if description.is_empty() {
        return;
    }
    let language = xml_info.language.as_deref().unwrap_or("").trim().to_uppercase();
    let wanted = if cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
        K::ClassDefinitionStmt
    } else {
        K::InterfaceStmt
    };
    let root = parse.syntax();
    let Some(stmt) = root.descendants().filter(|n| n.kind() == wanted).find(|n| {
        let tokens: Vec<String> = n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia())
            .map(|t| t.text().to_string())
            .collect();
        PUBLIC.is_match(&tokens.join(" "))
    }) else {
        return;
    };
    let Some(first) = stmt
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
    else {
        return;
    };
    let lines = cx.file.lines;
    let mut line = lines.position(first.text_range().start().into()).line as usize - 1;
    let mut block: Vec<(u32, &str)> = Vec::new();
    while line > 0 {
        line -= 1;
        let range = lines.line_range(line);
        let text = &cx.file.text[range.clone()];
        let indent = text.len() - text.trim_start().len();
        let comment = &text[indent..];
        if !comment.starts_with("\"!") {
            break;
        }
        block.insert(0, ((range.start + indent) as u32, comment));
    }
    if block.is_empty() {
        return;
    }
    let text = block.iter().map(|(_, c)| &c[2..]).collect::<Vec<_>>().join("\n");
    for m in PARAGRAPH.captures_iter(&text) {
        let attributes = m.get(1).expect("group").as_str();
        if !SHORTTEXT.is_match(attributes) {
            continue;
        }
        let lang = LANG
            .captures(attributes)
            .map(|c| c.get(1).expect("group").as_str().to_lowercase());
        if let Some(lang) = lang
            && !language.is_empty()
            && LANGUAGES.iter().find(|(iso, _)| *iso == lang).map(|(_, l)| *l) != Some(language.as_str())
        {
            continue;
        }
        let inner = m.get(2).expect("group").as_str();
        let shorttext = decode_html(&inner.split_whitespace().collect::<Vec<_>>().join(" "));
        if shorttext != description {
            let index = text[..m.get(0).expect("match").start()].matches('\n').count();
            let (at, comment) = block[index];
            cx.report(
                Span::new(at, at + comment.len() as u32),
                format!(
                    "Shorttext synchronized \"{shorttext}\" differs from the description in the XML \"{description}\", \
                     activation writes the shorttext into the description"
                ),
            );
            return;
        }
    }
}

fn decode_html(text: &str) -> String {
    static DEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(\d+);").expect("valid"));
    static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#x([0-9a-fA-F]+);").expect("valid"));
    let code = |n: Option<u32>| n.and_then(char::from_u32).map(String::from).unwrap_or_default();
    let s = DEC.replace_all(text, |c: &regex::Captures<'_>| code(c[1].parse().ok()));
    let s = HEX.replace_all(&s, |c: &regex::Captures<'_>| code(u32::from_str_radix(&c[1], 16).ok()));
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

declare_rule!(XmlConsistency);
