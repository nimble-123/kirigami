//! Semantic knowledge for the kirigami rules: which object a file belongs
//! to, and what the objects of a project and its dependencies declare.
//!
//! - [`abapgit::classify`] reads object type, name and part from an abapGit
//!   file name.
//! - [`Registry`] groups the files of a project into objects. It is built
//!   once per run and only read afterwards, by all rule threads in parallel.

pub mod abapgit;
mod registry;

pub use abapgit::{FileName, Language};
pub use registry::{FileId, Object, ObjectId, Registry, RegistryBuilder};
