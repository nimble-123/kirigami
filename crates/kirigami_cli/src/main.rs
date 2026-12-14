//! The `kirigami` binary.

use clap::{Args, Parser, Subcommand, ValueEnum};
use kirigami_engine::{Config, Dependency, Format, Input, Profile, collect, render};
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
    #[command(flatten)]
    check: CheckArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check files and directories (the default command).
    Check(CheckArgs),
    /// List the rules, or show the documentation of one rule.
    Rules(RulesArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum FormatArg {
    Pretty,
    Compact,
    Json,
    Sarif,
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
struct RulesArgs {
    /// The rule to document.
    rule: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::Check(args)) => check(args),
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

fn check(args: CheckArgs) -> Result<ExitCode, String> {
    if let Some(n) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build_global()
            .map_err(|e| e.to_string())?;
    }
    let config = load_config(&args)?;
    for dep in &config.dependencies {
        if let Dependency::Git { name, .. } = dep {
            eprintln!(
                "kirigami: warning: dependency `{name}`: Git repositories are not supported yet, \
                 the dependency is ignored"
            );
        }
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
    let report = kirigami_engine::check(&config, inputs);

    let format = match args.format {
        FormatArg::Pretty => Format::Pretty,
        FormatArg::Compact => Format::Compact,
        FormatArg::Json => Format::Json,
        FormatArg::Sarif => Format::Sarif,
    };
    let color = match args.color {
        ColorArg::Always => true,
        ColorArg::Never => false,
        ColorArg::Auto => std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
    };
    let out = render(format, &report, &config, color);
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.flush();
    Ok(match report.max_severity() {
        Some(abap_syntax::Severity::Error) => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    })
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
