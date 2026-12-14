//! The object registry.

use crate::abapgit::FileName;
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
}

impl Registry {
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

    /// The object a file belongs to.
    pub fn object_of(&self, file: FileId) -> Option<ObjectId> {
        self.file_object.get(&file).copied()
    }
}

/// Collects files and builds the [`Registry`].
#[derive(Debug, Default)]
pub struct RegistryBuilder {
    files: Vec<(FileId, FileName, bool)>,
}

impl RegistryBuilder {
    /// Adds a file with its abapGit name; `dependency` for files that only
    /// provide knowledge and are not linted.
    pub fn add(&mut self, file: FileId, name: FileName, dependency: bool) {
        self.files.push((file, name, dependency));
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
        let mut reg = Registry::default();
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
        }
        reg
    }
}
