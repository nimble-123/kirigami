//! The engine of kirigami: configuration and profiles, file selection,
//! the rule run with suppression, and the reporters.
//!
//! ```
//! use kirigami_engine::{Config, Input, check};
//!
//! let config = Config::from_toml("extends = \"all\"", ".").unwrap();
//! let report = check(&config, vec![Input::new("zreport.prog.abap", "DATA foo TYPE.\n")]);
//! assert_eq!(report.diagnostics[0].rule, "parser_error");
//! ```

pub mod config;
pub mod deps;
pub mod discover;
pub mod docs;
pub mod fix;
mod generated;
pub mod import;
pub mod model;
pub mod report;
mod run;
mod suppress;

pub use config::{
    ABAPLINT_FILE, ActiveRule, CONFIG_FILE, Config, ConfigError, Dependency, Profile, Resolved,
    SkipGenerated,
};
pub use discover::{DiscoverError, collect};
pub use fix::{FixOutcome, FixedFile, apply_edits, fix};
pub use import::{ImportError, Imported, import};
pub use model::{Model, ModelOptions};
pub use report::{Format, render, summary};
pub use run::{Diagnostic, INTERNAL_ERROR, Input, Report, ReportFile, Workspace, check};

/// Whether a file name is an abapGit name kirigami reads (ABAP, CDS or
/// metadata).
pub fn abapgit_name(name: &str) -> bool {
    kirigami_semantic::abapgit::classify(name).is_some()
}
