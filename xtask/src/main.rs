//! Developer tasks: `cargo xtask <task>`.

mod bench;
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

const USAGE: &str = "usage: cargo xtask <corpus|parity|bench> … [options]

  corpus fetch            clone the repositories of corpus/manifest.toml into corpus/repos/
  corpus lex              lex every file of the corpus: lossless, no lexer errors, timing
  corpus parse [--list]   parse every file of the corpus: lossless, no syntax errors, timing;
                          --list prints every error instead of a summary
  corpus lint             lint the corpus with profile `all`: no internal errors; findings
                          and time per rule
  corpus fix              apply the safe fixes of profile `all` in memory: a second fix
                          changes nothing
  parity [--path <dir>] [--profile clean|all]
                          compare the findings with the pinned abaplint (tools/parity) on
                          the corpus, or on the project in <dir>, with the profile clean
                          and with every rule at abaplint's defaults; differences must
                          be explained in corpus/parity-exceptions.toml
  bench [--path <dir>] [--no-abaplint] [--strict] [--write-baseline]
                          measure the corpus, the editor case and memory against
                          NFR-01 and corpus/bench-baseline.toml; --strict fails on a
                          regression, --write-baseline stores the results";

fn bench_options(args: &[&str]) -> Result<bench::Options, String> {
    let mut o = bench::Options {
        abaplint: true,
        ..bench::Options::default()
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--path" => o.path = Some(it.next().ok_or("--path needs a folder")?.to_string()),
            "--no-abaplint" => o.abaplint = false,
            "--strict" => o.strict = true,
            "--write-baseline" => o.write_baseline = true,
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    Ok(o)
}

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
        ["parity"] => parity::run(None, None),
        ["parity", "--path", dir] => parity::run(Some(dir), None),
        ["parity", "--profile", p] if parity::PROFILES.contains(p) => parity::run(None, Some(p)),
        ["parity", "--path", dir, "--profile", p] if parity::PROFILES.contains(p) => {
            parity::run(Some(dir), Some(p))
        }
        ["bench", rest @ ..] => bench_options(rest).and_then(bench::run),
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
