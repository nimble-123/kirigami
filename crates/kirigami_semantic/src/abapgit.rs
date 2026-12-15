//! File names in the abapGit format.
//!
//! abapGit stores every object as one or more files named
//! `<name>.<type>[.<part>].<extension>`: `zcl_foo.clas.abap`,
//! `zcl_foo.clas.locals_imp.abap`, `zfg.fugr.lzfgtop.abap`,
//! `zi_travel.ddls.asddls`, `zcl_foo.clas.xml`. A slash in a namespaced
//! name is written as `#` (`#dmo#cl_flight.clas.abap`).

use abap_syntax::cds::Dialect;

/// The language of a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// An ABAP program, class, interface, function group or include.
    Abap,
    /// The flow logic of a dynpro (`*.screen_NNNN.abap`).
    FlowLogic,
    /// A source of the CDS family.
    Cds(Dialect),
    /// Metadata of an object (`*.xml`).
    Xml,
    /// Metadata in the ABAP file format (`*.json`, AFF); only listed, not read.
    Json,
}

impl Language {
    pub fn is_abap(self) -> bool {
        matches!(self, Language::Abap | Language::FlowLogic)
    }
}

/// What the name of a file says about its object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileName {
    /// Object type in upper case: `CLAS`, `INTF`, `PROG`, `FUGR`, `DDLS`, … .
    pub object_type: String,
    /// Object name in upper case, with `/` for a namespace.
    pub object_name: String,
    /// The part between type and extension, in lower case: `locals_imp`,
    /// `testclasses`, `screen_0100`, the include of a function group.
    pub part: Option<String>,
    pub language: Language,
}

impl FileName {
    /// Whether the file is the main source of its object (no part).
    pub fn is_main(&self) -> bool {
        self.part.is_none()
    }
}

/// Reads an abapGit file name from a path; the directories are ignored.
/// `None` for files that are not ABAP, CDS or object metadata.
///
/// A file without object type (`report.abap`, `zi_a.asddls`) counts as a
/// program or as the CDS object its extension names, so that single files
/// outside abapGit can be checked too.
pub fn classify(path: &str) -> Option<FileName> {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let lower = file.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('.').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let ext = parts.pop()?;
    let name = parts.remove(0);
    let object_type = if parts.is_empty() {
        match ext {
            "abap" => "prog",
            "asddls" => "ddls",
            "asddlxs" => "ddlx",
            "asdcls" => "dcls",
            "asbdef" => "bdef",
            "srvdsrv" => "srvd",
            _ => return None,
        }
    } else {
        parts.remove(0)
    };
    let part = (!parts.is_empty()).then(|| parts.join("."));
    let language = match ext {
        "abap" if part.as_deref().is_some_and(|p| p.starts_with("screen_")) => Language::FlowLogic,
        "abap" => Language::Abap,
        "asddls" => Language::Cds(Dialect::Ddls),
        "asddlxs" => Language::Cds(Dialect::Ddlx),
        "asdcls" => Language::Cds(Dialect::Dcl),
        "asbdef" => Language::Cds(Dialect::Bdef),
        "srvdsrv" => Language::Cds(Dialect::Srvd),
        "xml" => Language::Xml,
        "json" => Language::Json,
        _ => return None,
    };
    Some(FileName {
        object_type: object_type.to_ascii_uppercase(),
        object_name: name.replace('#', "/").to_ascii_uppercase(),
        part,
        language,
    })
}
