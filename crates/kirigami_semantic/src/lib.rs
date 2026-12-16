//! Semantic knowledge for the kirigami rules: which object a file belongs
//! to, and what the objects of a project and its dependencies declare.
//!
//! - [`abapgit::classify`] reads object type, name and part from an abapGit
//!   file name.
//! - [`FileInfo::of_abap`] collects what an ABAP file declares: class
//!   definitions and implementations, interfaces, methods, aliases.
//! - [`Registry`] groups the files of a project into objects and keeps what
//!   they declare. It is built once per run and only read afterwards, by all
//!   rule threads in parallel.

pub mod abapgit;
pub mod builtin;
pub mod ddic;
pub mod exprtype;
pub mod includes;
pub mod info;
mod registry;
pub mod symbols;
pub mod typeref;
pub mod types;
pub mod typing;
pub mod xml;

pub use abapgit::{FileName, Language};
pub use info::FileInfo;
pub use registry::{FileId, Object, ObjectId, Registry, RegistryBuilder};
