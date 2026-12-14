//! The `kirigami` binary.

use clap::{Args, Parser, Subcommand, ValueEnum};
use kirigami_engine::{Config, FixedFile, Format, Input, Profile, Report, collect, render};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// kirigami: a fast linter for ABAP and the CDS family.
#[derive(Debug, Parser)]
#[command(
    name = "kirigami",
    version,
    about,
    long_about = None,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Run the language server on stdin and stdout.
    #[arg(long, exclusive = true)]
    lsp: bool,
    #[command(flatten)]
    check: CheckArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check files and directories (the default command).
    Check(CheckArgs),
    /// Apply the safe fixes of the findings.
    Fix(FixArgs),
    /// Translate an abaplint.json into a kirigami.toml.
    Import(ImportArgs),
    /// List the rules, or show the documentation of one rule.
    Rules(RulesArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum FormatArg {
    Pretty,
    Compact,
    Json,
    Sarif,
    Github,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ColorArg {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Args)]
struct CheckArgs {
    /// Files and directories to check; the current directory by default.
    paths: Vec<PathBuf>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Pretty)]
    format: FormatArg,
    /// The configuration file; by default `kirigami.toml` is searched in the
    /// first path and its parents.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Read the source from stdin and report it under this path.
    #[arg(long, value_name = "PATH")]
    stdin_filepath: Option<PathBuf>,
    /// Number of threads; all cores by default.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// When to color the output.
    #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
    color: ColorArg,
}

#[derive(Debug, Args)]
struct FixArgs {
    #[command(flatten)]
    check: CheckArgs,
    /// Print the changes as a unified diff instead of writing them; the exit
    /// code is 1 if a file would change.
    #[arg(long)]
    diff: bool,
}

#[derive(Debug, Args)]
struct ImportArgs {
    /// The abaplint configuration.
    #[arg(default_value = "abaplint.json")]
    file: PathBuf,
    /// Where to write; `kirigami.toml` next to the input by default, `-` for
    /// stdout.
    #[arg(long, short, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Overwrite an existing file.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct RulesArgs {
    /// The rule to document.
    rule: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.lsp {
        return match kirigami_lsp::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kirigami: error: language server: {e}");
                ExitCode::from(2)
            }
        };
    }
    let result = match cli.command {
        Some(Command::Check(args)) => check(args),
        Some(Command::Fix(args)) => fix(args),
        Some(Command::Import(args)) => import(args),
        Some(Command::Rules(args)) => rules(args),
        None => check(cli.check),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("kirigami: error: {message}");
            ExitCode::from(2)
        }
    }
}

fn load_config(args: &CheckArgs) -> Result<Config, String> {
    if let Some(path) = &args.config {
        return Config::load(path).map_err(|e| e.to_string());
    }
    let start = args
        .stdin_filepath
        .as_ref()
        .or(args.paths.first())
        .map_or_else(|| PathBuf::from("."), PathBuf::clone);
    let dir = if start.is_dir() {
        start
    } else {
        start
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    };
    match Config::discover(&dir) {
        Some(file) => Config::load(&file).map_err(|e| e.to_string()),
        None => Ok(Config::default_for(".")),
    }
}

/// The configuration, the inputs and the source from stdin, if any.
fn prepare(args: &CheckArgs) -> Result<(Config, Vec<Input>), String> {
    if let Some(n) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build_global()
            .map_err(|e| e.to_string())?;
    }
    let mut config = load_config(args)?;
    let cache = kirigami_engine::deps::default_cache_dir();
    for w in kirigami_engine::deps::resolve(&mut config, &cache) {
        eprintln!("kirigami: warning: {w}");
    }
    let mut inputs = Vec::new();
    if let Some(path) = &args.stdin_filepath {
        let mut bytes = Vec::new();
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|e| format!("cannot read stdin: {e}"))?;
        let display = kirigami_engine::discover::display(path);
        inputs.push(Input::new(display, bytes));
        // folder dependencies still count
        let mut deps = collect(&config, &[]).map_err(|e| e.to_string())?;
        inputs.append(&mut deps);
    } else {
        let paths = if args.paths.is_empty() {
            vec![PathBuf::from(".")]
        } else {
            args.paths.clone()
        };
        inputs = collect(&config, &paths).map_err(|e| e.to_string())?;
    }
    Ok((config, inputs))
}

fn format_of(arg: FormatArg) -> Format {
    match arg {
        FormatArg::Pretty => Format::Pretty,
        FormatArg::Compact => Format::Compact,
        FormatArg::Json => Format::Json,
        FormatArg::Sarif => Format::Sarif,
        FormatArg::Github => Format::Github,
        FormatArg::Agent => Format::Agent,
    }
}

fn color_of(arg: ColorArg, terminal: bool) -> bool {
    match arg {
        ColorArg::Always => true,
        ColorArg::Never => false,
        ColorArg::Auto => terminal && std::env::var_os("NO_COLOR").is_none(),
    }
}

fn exit_code(report: &Report) -> ExitCode {
    match report.max_severity() {
        Some(abap_syntax::Severity::Error) => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    }
}

fn write_stdout(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

fn check(args: CheckArgs) -> Result<ExitCode, String> {
    let (config, inputs) = prepare(&args)?;
    let report = kirigami_engine::check(&config, inputs);
    let color = color_of(args.color, std::io::stdout().is_terminal());
    let out = render(format_of(args.format), &report, &config, color);
    write_stdout(out.as_bytes());
    Ok(exit_code(&report))
}

fn fix(args: FixArgs) -> Result<ExitCode, String> {
    let (config, inputs) = prepare(&args.check)?;
    let stdin = args.check.stdin_filepath.is_some();
    let stdin_bytes = if stdin {
        inputs.first().map(|i| i.bytes.clone()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let outcome = kirigami_engine::fix(&config, inputs);
    if args.diff {
        let mut out = String::new();
        for f in &outcome.files {
            out.push_str(&unified_diff(f));
        }
        write_stdout(out.as_bytes());
        return Ok(if outcome.files.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    if stdin {
        // the fixed source goes to stdout, as formatters do
        let fixed = outcome
            .files
            .first()
            .map_or(stdin_bytes, |f| f.fixed.clone());
        write_stdout(&fixed);
    } else {
        for f in &outcome.files {
            std::fs::write(&f.path, &f.fixed)
                .map_err(|e| format!("cannot write {}: {e}", f.path))?;
        }
        let color = color_of(args.check.color, std::io::stdout().is_terminal());
        let out = render(
            format_of(args.check.format),
            &outcome.report,
            &config,
            color,
        );
        write_stdout(out.as_bytes());
    }
    let applied = outcome.applied();
    if applied > 0 {
        eprintln!(
            "kirigami: fixed {applied} {} in {} {}",
            if applied == 1 { "finding" } else { "findings" },
            outcome.files.len(),
            if outcome.files.len() == 1 {
                "file"
            } else {
                "files"
            }
        );
    }
    Ok(exit_code(&outcome.report))
}

fn import(args: ImportArgs) -> Result<ExitCode, String> {
    let json = std::fs::read_to_string(&args.file)
        .map_err(|e| format!("cannot read {}: {e}", args.file.display()))?;
    let imported =
        kirigami_engine::import(&json).map_err(|e| format!("{}: {e}", args.file.display()))?;
    for w in &imported.warnings {
        eprintln!("kirigami: warning: not imported: {w}");
    }
    let output = args.output.unwrap_or_else(|| {
        args.file
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(kirigami_engine::CONFIG_FILE)
    });
    if output == Path::new("-") {
        write_stdout(imported.toml.as_bytes());
        return Ok(ExitCode::SUCCESS);
    }
    if output.exists() && !args.force {
        return Err(format!(
            "{} exists; pass --force to overwrite it",
            output.display()
        ));
    }
    std::fs::write(&output, &imported.toml)
        .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
    eprintln!("kirigami: wrote {}", output.display());
    Ok(ExitCode::SUCCESS)
}

fn unified_diff(file: &FixedFile) -> String {
    let old = String::from_utf8_lossy(&file.original);
    let new = String::from_utf8_lossy(&file.fixed);
    similar::TextDiff::from_lines(old.as_ref(), new.as_ref())
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{}", file.path), &format!("b/{}", file.path))
        .to_string()
}

fn rules(args: RulesArgs) -> Result<ExitCode, String> {
    let mut out = String::new();
    let in_profile = |profile: Profile, id: &str| profile.rules().contains_key(id);
    match args.rule {
        None => {
            out.push_str("rule                          group        severity  profiles\n");
            for e in kirigami_rules::all() {
                let profiles: Vec<&str> = Profile::ALL
                    .iter()
                    .filter(|p| in_profile(**p, e.meta.id))
                    .map(|p| p.as_str())
                    .collect();
                out.push_str(&format!(
                    "{:<29} {:<12} {:<9} {}\n",
                    e.meta.id,
                    e.meta.group.as_str(),
                    e.meta.severity.as_str(),
                    profiles.join(", ")
                ));
            }
        }
        Some(id) => {
            let e = kirigami_rules::find(&id)
                .ok_or_else(|| format!("unknown rule `{id}`; `kirigami rules` lists all rules"))?;
            let m = e.meta;
            out.push_str(&format!("{}: {}\n\n{}\n\n", m.id, m.title, m.description));
            out.push_str(&format!("group:    {}\n", m.group.as_str()));
            out.push_str(&format!("severity: {}\n", m.severity.as_str()));
            let tags: Vec<&str> = m.tags.iter().map(|t| t.as_str()).collect();
            out.push_str(&format!("tags:     {}\n", tags.join(", ")));
            let profiles: Vec<&str> = Profile::ALL
                .iter()
                .filter(|p| in_profile(**p, m.id))
                .map(|p| p.as_str())
                .collect();
            out.push_str(&format!("profiles: {}\n", profiles.join(", ")));
            if let Some(p) = m.pragma {
                out.push_str(&format!("pragma:   ##{p}\n"));
            }
            if let Some(p) = m.pseudo_comment {
                out.push_str(&format!("pseudo comment: \"#EC {p}\n"));
            }
            if !m.bad_example.is_empty() {
                out.push_str(&format!("\nbad:\n{}\n", indent(m.bad_example)));
            }
            if !m.good_example.is_empty() {
                out.push_str(&format!("\ngood:\n{}\n", indent(m.good_example)));
            }
            if !m.options.is_empty() {
                out.push_str("\noptions:\n");
                for o in m.options {
                    out.push_str(&format!("  {}: {}\n", o.name, o.description));
                }
            }
            let mut section = toml::Table::new();
            section.insert("severity".into(), m.severity.as_str().into());
            section.extend(e.defaults());
            let mut rules = toml::Table::new();
            rules.insert(m.id.into(), section.into());
            let mut doc = toml::Table::new();
            doc.insert("rules".into(), rules.into());
            out.push_str(&format!(
                "\ndefault configuration:\n{}",
                indent(&toml::to_string(&doc).unwrap_or_default())
            ));
            out.push('\n');
        }
    }
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
    Ok(ExitCode::SUCCESS)
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}
