//! The object registry.

use crate::abapgit::FileName;
use crate::info::FileInfo;
use std::collections::HashMap;

/// Index of a file in the run, as the engine numbers them.
pub type FileId = usize;
/// Index of an object in the [`Registry`].
pub type ObjectId = usize;

/// An object in the abapGit sense: all files with the same type and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub object_type: String,
    pub name: String,
    /// The files of the object, main file first, then by part.
    pub files: Vec<FileId>,
    /// Whether the object comes from a dependency (not linted).
    pub dependency: bool,
}

/// All objects of a run: the project's and those of its dependencies.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    objects: Vec<Object>,
    by_key: HashMap<(String, String), ObjectId>,
    file_object: HashMap<FileId, ObjectId>,
    infos: HashMap<FileId, FileInfo>,
    names: HashMap<FileId, FileName>,
    include_graph: std::sync::OnceLock<crate::includes::IncludeGraph>,
    /// The project files that mention a name free or after `->`, `=>` and
    /// `~`, by name; kept up to date by `set_info`.
    mentions: HashMap<String, std::collections::BTreeSet<FileId>>,
}

impl Registry {
    /// The abapGit name of a file of the registry.
    pub fn name_of(&self, file: FileId) -> Option<&FileName> {
        self.names.get(&file)
    }

    /// The file abaplint reports object findings in: the main ABAP source
    /// if there is one (it sorts before the metadata), else the metadata,
    /// else the first file.
    pub fn first_file(&self, object: ObjectId) -> Option<FileId> {
        let files = &self.objects[object].files;
        let main = |abap: bool| {
            files.iter().copied().find(|f| {
                self.names
                    .get(f)
                    .is_some_and(|n| n.is_main() && (n.language == crate::Language::Xml) != abap)
            })
        };
        main(true)
            .or_else(|| main(false))
            .or_else(|| files.first().copied())
    }

    /// The metadata file of an object (`zcl_foo.clas.xml`), if it has one.
    pub fn main_xml(&self, object: ObjectId) -> Option<FileId> {
        self.objects[object].files.iter().copied().find(|f| {
            self.names
                .get(f)
                .is_some_and(|n| n.is_main() && n.language == crate::Language::Xml)
        })
    }

    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    pub fn object(&self, id: ObjectId) -> &Object {
        &self.objects[id]
    }

    /// The object of a type (`CLAS`) and name, both case-insensitive.
    pub fn find(&self, object_type: &str, name: &str) -> Option<ObjectId> {
        self.by_key
            .get(&(object_type.to_ascii_uppercase(), name.to_ascii_uppercase()))
            .copied()
    }

    /// The data definition that defines the entity or `@AbapCatalog.sqlViewName`
    /// of the name, and whether it was found by its entity name.
    pub fn find_cds(&self, name: &str) -> Option<(ObjectId, bool)> {
        let upper = name.to_ascii_uppercase();
        self.objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.object_type == "DDLS")
            .find_map(|(i, _)| {
                let id: ObjectId = i;
                self.files_of(id).find_map(|(_, info)| {
                    if info.cds_entity.as_deref() == Some(upper.as_str()) {
                        Some((id, true))
                    } else if info.cds_sql_view.as_deref() == Some(upper.as_str()) {
                        Some((id, false))
                    } else {
                        None
                    }
                })
            })
    }

    /// The object a file belongs to.
    pub fn object_of(&self, file: FileId) -> Option<ObjectId> {
        self.file_object.get(&file).copied()
    }

    /// What a file declares; empty for files without declarations.
    pub fn info(&self, file: FileId) -> &FileInfo {
        static EMPTY: std::sync::OnceLock<FileInfo> = std::sync::OnceLock::new();
        self.infos
            .get(&file)
            .unwrap_or_else(|| EMPTY.get_or_init(FileInfo::default))
    }

    /// Replaces what a file declares, for a file whose name, and so whose
    /// object, stays the same.
    pub fn set_info(&mut self, file: FileId, info: FileInfo) {
        self.include_graph = std::sync::OnceLock::new();
        let project = self.is_project_file(file);
        if project {
            let old = self.info(file).mention_keys();
            for name in &old {
                if let Some(files) = self.mentions.get_mut(name) {
                    files.remove(&file);
                }
            }
            for name in info.mention_keys() {
                self.mentions.entry(name).or_default().insert(file);
            }
        }
        if info == FileInfo::default() {
            self.infos.remove(&file);
        } else {
            self.infos.insert(file, info);
        }
    }

    fn is_project_file(&self, file: FileId) -> bool {
        self.object_of(file)
            .is_some_and(|o| !self.objects[o].dependency)
    }

    /// The project files that may mention a member (attribute, method
    /// parameter) or type called `name` (upper case, see `Decl::key`), free
    /// or after `->`, `=>` or `~`, and the metadata that refers to a
    /// dictionary object (`DDIC_PREFIX` and the name).
    pub fn files_mentioning(&self, name: &str) -> impl Iterator<Item = FileId> + '_ {
        self.mentions.get(name).into_iter().flatten().copied()
    }

    /// The `INCLUDE` graph of the run, built on first use.
    pub fn include_graph(&self) -> &crate::includes::IncludeGraph {
        self.include_graph
            .get_or_init(|| crate::includes::IncludeGraph::build(self))
    }

    /// The files of an object with what they declare.
    pub fn files_of(&self, object: ObjectId) -> impl Iterator<Item = (FileId, &FileInfo)> + '_ {
        self.objects[object]
            .files
            .iter()
            .map(move |f| (*f, self.info(*f)))
    }
}

/// Collects files and builds the [`Registry`].
#[derive(Debug, Default)]
pub struct RegistryBuilder {
    files: Vec<(FileId, FileName, bool)>,
    infos: HashMap<FileId, FileInfo>,
}

impl RegistryBuilder {
    /// Adds a file with its abapGit name; `dependency` for files that only
    /// provide knowledge and are not linted.
    pub fn add(&mut self, file: FileId, name: FileName, dependency: bool) {
        self.files.push((file, name, dependency));
    }

    /// Adds a file with what it declares.
    pub fn add_with_info(
        &mut self,
        file: FileId,
        name: FileName,
        dependency: bool,
        info: FileInfo,
    ) {
        if info != FileInfo::default() {
            self.infos.insert(file, info);
        }
        self.add(file, name, dependency);
    }

    pub fn build(mut self) -> Registry {
        self.files.sort_by(|a, b| {
            (&a.1.object_type, &a.1.object_name, a.2, &a.1.part, a.0).cmp(&(
                &b.1.object_type,
                &b.1.object_name,
                b.2,
                &b.1.part,
                b.0,
            ))
        });
        let mut reg = Registry {
            infos: std::mem::take(&mut self.infos),
            ..Registry::default()
        };
        for (file, name, dependency) in self.files {
            let key = (name.object_type.clone(), name.object_name.clone());
            let id = *reg.by_key.entry(key).or_insert_with(|| {
                reg.objects.push(Object {
                    object_type: name.object_type.clone(),
                    name: name.object_name.clone(),
                    files: Vec::new(),
                    dependency,
                });
                reg.objects.len() - 1
            });
            // a project object hides a dependency object of the same name
            if reg.objects[id].dependency && !dependency {
                reg.objects[id].dependency = false;
                reg.objects[id].files.clear();
            } else if !reg.objects[id].dependency && dependency {
                continue;
            }
            reg.objects[id].files.push(file);
            reg.file_object.insert(file, id);
            reg.names.insert(file, name);
        }
        let mut mentions: HashMap<String, std::collections::BTreeSet<FileId>> = HashMap::new();
        for (file, info) in &reg.infos {
            if reg.is_project_file(*file) {
                for name in info.mention_keys() {
                    mentions.entry(name).or_default().insert(*file);
                }
            }
        }
        reg.mentions = mentions;
        reg
    }
}
