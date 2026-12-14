//! The `kirigami` binary.

use clap::Parser;
use std::process::ExitCode;

/// kirigami: a fast linter for ABAP and the CDS family.
#[derive(Debug, Parser)]
#[command(name = "kirigami", version, about, long_about = None)]
struct Cli {}

fn main() -> ExitCode {
    let _cli = Cli::parse();
    eprintln!(
        "kirigami {}: no commands are available yet; see `kirigami --help`.",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::from(2)
}
