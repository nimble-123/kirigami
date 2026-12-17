//! The release catalog (`[catalog]` in `kirigami.toml`, FR-36): what a
//! local JSON file says about objects outside the project (released,
//! deprecated, not released, successor). kirigami ships no such data and
//! never fetches it.
//!
//! Two formats are read:
//!
//! - kirigami's own: `{"version": 1, "objects": [{"type": "CLAS",
//!   "name": "CL_ABAP_TYPEDESCR", "state": "released", "successor":
//!   null}]}`; `type` may be left out to match any type;
//! - SAP's list of released objects (the `objectReleaseInfo` files of
//!   `SAP/abap-atc-cr-cv-s4hc`): `tadirObject`, `tadirObjName`, `state`
//!   and the first of `successors`.

use super::refs::Reference;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// One object of the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// The object type (`CLAS`, `INTF`, `FUNC`, `TABL`, `DDLS`, …); empty
    /// matches any type.
    #[serde(rename = "type", default)]
    pub object_type: String,
    pub name: String,
    pub state: String,
    #[serde(default)]
    pub successor: Option<String>,
}

/// A catalog, by type and name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    entries: HashMap<(String, String), CatalogEntry>,
}

#[derive(Deserialize)]
struct Native {
    #[allow(dead_code)]
    version: u32,
    objects: Vec<CatalogEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SapList {
    object_release_info: Vec<SapEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SapEntry {
    tadir_object: String,
    tadir_obj_name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    successors: Vec<SapSuccessor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SapSuccessor {
    #[serde(default)]
    tadir_obj_name: String,
}

/// What the catalog added to a model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CatalogReport {
    /// The catalog file as configured.
    pub path: Option<String>,
    pub entries: u32,
    /// External references the catalog knows.
    pub matched: u32,
    /// External targets the catalog does not know, by kind and name.
    pub unmatched: Vec<Unmatched>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Unmatched {
    pub kind: String,
    pub name: String,
}

/// The catalog type of a target kind.
fn type_of(kind: &str) -> &'static str {
    match kind {
        "class" => "CLAS",
        "interface" => "INTF",
        "function" => "FUNC",
        "table" => "TABL",
        "view" => "VIEW",
        "cds" => "DDLS",
        "program" => "PROG",
        "transaction" => "TRAN",
        "data_element" => "DTEL",
        "table_type" => "TTYP",
        _ => "",
    }
}

impl Catalog {
    /// Reads a catalog in one of the two formats.
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let entries: Vec<CatalogEntry> = if let Ok(n) = serde_json::from_str::<Native>(text) {
            n.objects
        } else {
            let sap: SapList = serde_json::from_str(text).map_err(|e| {
                format!("not a kirigami catalog (version, objects) nor a list of released objects (objectReleaseInfo): {e}")
            })?;
            sap.object_release_info
                .into_iter()
                .map(|e| CatalogEntry {
                    object_type: e.tadir_object,
                    name: e.tadir_obj_name,
                    state: e.state,
                    successor: e
                        .successors
                        .into_iter()
                        .map(|s| s.tadir_obj_name)
                        .find(|s| !s.is_empty()),
                })
                .collect()
        };
        let mut out = Catalog::default();
        for e in entries {
            out.entries.insert(
                (
                    e.object_type.to_ascii_uppercase(),
                    e.name.to_ascii_uppercase(),
                ),
                e,
            );
        }
        Ok(out)
    }

    pub fn load(path: &std::path::Path) -> Result<Catalog, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read catalog {}: {e}", path.display()))?;
        Catalog::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn find(&self, kind: &str, name: &str) -> Option<&CatalogEntry> {
        let name = name.to_ascii_uppercase();
        let t = type_of(kind);
        self.entries
            .get(&(t.to_string(), name.clone()))
            .or_else(|| self.entries.get(&(String::new(), name.clone())))
            .or_else(|| {
                // a class may be listed as an interface and the other way
                // round when the reference could not tell
                matches!(kind, "class" | "interface" | "unknown")
                    .then(|| {
                        ["CLAS", "INTF"]
                            .iter()
                            .find_map(|t| self.entries.get(&(t.to_string(), name.clone())))
                    })
                    .flatten()
            })
    }

    /// Annotates the external targets of the references.
    pub fn annotate(&self, references: &mut [Reference]) -> CatalogReport {
        let mut matched = 0;
        let mut unmatched = BTreeSet::new();
        for r in references.iter_mut() {
            if r.to.resolved != "external" {
                continue;
            }
            match self.find(&r.to.kind, &r.to.name) {
                Some(e) => {
                    matched += 1;
                    r.to.release_state = Some(e.state.clone());
                    r.to.successor.clone_from(&e.successor);
                }
                None => {
                    unmatched.insert(Unmatched {
                        kind: r.to.kind.clone(),
                        name: r.to.name.clone(),
                    });
                }
            }
        }
        CatalogReport {
            path: None,
            entries: self.entries.len() as u32,
            matched,
            unmatched: unmatched.into_iter().collect(),
        }
    }
}
