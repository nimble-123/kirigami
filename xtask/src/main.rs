//! Developer tasks: `cargo xtask <task>`.

mod corpus;

use std::path::PathBuf;
use std::process::ExitCode;

/// The workspace root.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace")
        .to_path_buf()
}

const USAGE: &str = "usage: cargo xtask corpus <fetch|lex>

  corpus fetch   clone the repositories of corpus/manifest.toml into corpus/repos/
  corpus lex     lex every file of the corpus: lossless, no lexer errors, timing";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["corpus", "fetch"] => corpus::fetch(),
        ["corpus", "lex"] => corpus::lex(),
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
