//! Developer tasks: `cargo xtask <task>`.

mod corpus;
mod parity;

use std::path::PathBuf;
use std::process::ExitCode;

/// The workspace root.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace")
        .to_path_buf()
}

const USAGE: &str = "usage: cargo xtask <corpus|parity> … [options]

  corpus fetch            clone the repositories of corpus/manifest.toml into corpus/repos/
  corpus lex              lex every file of the corpus: lossless, no lexer errors, timing
  corpus parse [--list]   parse every file of the corpus: lossless, no syntax errors, timing;
                          --list prints every error instead of a summary
  corpus lint             lint the corpus with profile `all`: no internal errors; findings
                          and time per rule
  corpus fix              apply the safe fixes of profile `all` in memory: a second fix
                          changes nothing
  parity [--path <dir>]   compare the findings with the pinned abaplint (tools/parity) on
                          the corpus, or on the project in <dir>; differences must be
                          explained in corpus/parity-exceptions.toml";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["corpus", "fetch"] => corpus::fetch(),
        ["corpus", "lex"] => corpus::lex(),
        ["corpus", "parse"] => corpus::parse(false),
        ["corpus", "parse", "--list"] => corpus::parse(true),
        ["corpus", "lint"] => corpus::lint(),
        ["corpus", "fix"] => corpus::fix(),
        ["parity"] => parity::run(None),
        ["parity", "--path", dir] => parity::run(Some(dir)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
