//! The `kirigami` binary.

use clap::{Args, Parser, Subcommand, ValueEnum};
use kirigami_engine::{Config, FixedFile, Format, Input, Report, collect, render};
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
    #[arg(
        long,
        conflicts_with_all = ["mcp", "paths", "format", "config", "stdin_filepath", "threads", "color"]
    )]
    lsp: bool,
    /// Accepted with `--lsp`: language clients such as vscode-languageclient
    /// append it to name the transport, and stdio is the only one.
    #[arg(long, hide = true, requires = "lsp")]
    stdio: bool,
    /// Run the MCP server for AI agents on stdin and stdout.
    #[arg(long, exclusive = true)]
    mcp: bool,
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
    /// Write a machine-readable model of the project: objects, packages,
    /// metrics, references, CDS facts, reachability, security facts.
    Model(ModelArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ModelFormat {
    Json,
}

#[derive(Debug, Args)]
struct ModelArgs {
    /// Files and directories to model; the current directory by default.
    paths: Vec<PathBuf>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = ModelFormat::Json)]
    format: ModelFormat,
    /// Add the statement stream of every file.
    #[arg(long)]
    statements: bool,
    /// The configuration file, as for `check`.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Do not import an `abaplint.json` when there is no `kirigami.toml`.
    #[arg(long, conflicts_with = "config")]
    no_abaplint_config: bool,
    /// Number of threads; all cores by default.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// Store per-file facts in this folder and reuse them.
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
    /// Only report the objects changed since this Git revision, with the
    /// objects that reference them.
    #[arg(long, value_name = "REV")]
    changed_since: Option<String>,
    /// The name of the topmost package, for the names of subpackages.
    #[arg(long, value_name = "NAME")]
    root_package: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum FormatArg {
    Pretty,
    Compact,
    Json,
    Sarif,
    Github,
    Agent,
    /// abaplint's JSON (`abaplint --format json`).
    Abaplint,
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
    /// first path and its parents. Without one, an `abaplint.json` found
    /// there is imported into a `kirigami.toml` beside it. A `.json` file
    /// given here is read as abaplint configuration, without writing.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Do not import an `abaplint.json` when there is no `kirigami.toml`.
    #[arg(long, conflicts_with = "config")]
    no_abaplint_config: bool,
    /// Stop with an error when an imported `abaplint.json` has settings
    /// that kirigami cannot honor, instead of warning.
    #[arg(long)]
    strict_import: bool,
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
    /// Stop with an error, without writing, when settings are not imported.
    #[arg(long)]
    strict_import: bool,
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
    if cli.mcp {
        return match kirigami_mcp::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kirigami: error: MCP server: {e}");
                ExitCode::from(2)
            }
        };
    }
    let result = match cli.command {
        Some(Command::Check(args)) => check(args),
        Some(Command::Fix(args)) => fix(args),
        Some(Command::Import(args)) => import(args),
        Some(Command::Rules(args)) => rules(args),
        Some(Command::Model(args)) => model(args),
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
        let config = Config::load(path).map_err(|e| e.to_string())?;
        for w in &config.import_warnings {
            eprintln!("kirigami: warning: {}: not imported: {w}", path.display());
        }
        strict(args.strict_import, &config.import_warnings, path)?;
        return Ok(config);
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
    // checked before `resolve`, which writes the import
    if args.strict_import
        && !args.no_abaplint_config
        && Config::discover(&dir).is_none()
        && let Some(json) = Config::discover_abaplint(&dir)
    {
        let config = Config::load(&json).map_err(|e| e.to_string())?;
        for w in &config.import_warnings {
            eprintln!("kirigami: warning: not imported: {w}");
        }
        strict(true, &config.import_warnings, &json)?;
    }
    let resolved = Config::resolve(&dir, !args.no_abaplint_config, Path::new("."))
        .map_err(|e| e.to_string())?;
    if let Some(json) = &resolved.imported_from {
        for w in &resolved.warnings {
            eprintln!("kirigami: warning: not imported: {w}");
        }
        match (&resolved.written, &resolved.write_error) {
            (Some(toml), _) => eprintln!(
                "kirigami: note: no kirigami.toml found; imported {} into {} (--no-abaplint-config skips this)",
                json.display(),
                toml.display()
            ),
            (None, Some(e)) => eprintln!(
                "kirigami: warning: {e}; using {} as imported, without writing it",
                json.display()
            ),
            (None, None) => {}
        }
    }
    Ok(resolved.config)
}

/// With `--strict-import`, settings that were not imported are an error.
fn strict(strict: bool, warnings: &[String], json: &Path) -> Result<(), String> {
    if strict && !warnings.is_empty() {
        return Err(format!(
            "{}: {} {} not imported (--strict-import)",
            json.display(),
            warnings.len(),
            if warnings.len() == 1 {
                "setting"
            } else {
                "settings"
            }
        ));
    }
    Ok(())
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
        let paths = if !args.paths.is_empty() {
            args.paths.clone()
        } else if !config.paths.is_empty() {
            // the folders the configuration names, relative to its folder
            config.paths.iter().map(|p| config.root.join(p)).collect()
        } else {
            vec![PathBuf::from(".")]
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
        FormatArg::Abaplint => Format::Abaplint,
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
    strict(args.strict_import, &imported.warnings, &args.file)?;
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
    let out = match args.rule {
        None => kirigami_engine::docs::rule_table(),
        Some(id) => kirigami_engine::docs::rule_doc(&id)?,
    };
    write_stdout(out.as_bytes());
    Ok(ExitCode::SUCCESS)
}

fn model(args: ModelArgs) -> Result<ExitCode, String> {
    let check = CheckArgs {
        paths: args.paths.clone(),
        format: FormatArg::Json,
        config: args.config.clone(),
        no_abaplint_config: args.no_abaplint_config,
        strict_import: false,
        stdin_filepath: None,
        threads: args.threads,
        color: ColorArg::Never,
    };
    let (config, inputs) = prepare(&check)?;
    let ModelFormat::Json = args.format;
    let mut options = kirigami_engine::ModelOptions {
        statements: args.statements,
        cache_dir: args.cache_dir.clone(),
        root_package: args.root_package.clone(),
        ..Default::default()
    };
    if let Some(dir) = &args.cache_dir
        && let Err(e) = kirigami_engine::model::prepare_cache_dir(dir)
    {
        eprintln!(
            "kirigami: warning: cannot use the cache folder {} ({e}); running without a cache",
            dir.display()
        );
        options.cache_dir = None;
    }
    if let Some(path) = &config.catalog {
        let full = config.root.join(path);
        options.catalog = Some(kirigami_engine::model::Catalog::load(&full)?);
        options.catalog_path = Some(path.display().to_string().replace('\\', "/"));
    }
    if let Some(rev) = &args.changed_since {
        options.changed = Some(changed_files(&config.root, rev)?);
        options.changed_since = Some(rev.clone());
    }
    let model = kirigami_engine::model::model(&config, inputs, &options);
    write_stdout(kirigami_engine::model::render(&model).as_bytes());
    Ok(ExitCode::SUCCESS)
}

/// The files changed since a Git revision (committed, staged, in the
/// working tree, and new files), relative to `root`, with `/`.
fn changed_files(root: &Path, rev: &str) -> Result<Vec<String>, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let top = git(&["rev-parse", "--show-toplevel"])?;
    let top = PathBuf::from(top.trim());
    let names: Vec<String> = git(&["diff", "--name-only", rev, "--"])?
        .lines()
        .map(str::to_string)
        .collect();
    // `ls-files` names files relative to `root`, `diff` relative to the top
    let root_abs = std::fs::canonicalize(root).map_err(|e| e.to_string())?;
    let top_abs = std::fs::canonicalize(&top).map_err(|e| e.to_string())?;
    let prefix = root_abs
        .strip_prefix(&top_abs)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let untracked: Vec<String> = git(&["ls-files", "--others", "--exclude-standard"])?
        .lines()
        .map(str::to_string)
        .collect();
    let mut out: Vec<String> = names
        .into_iter()
        .filter_map(|n| {
            if prefix.is_empty() {
                Some(n)
            } else {
                n.strip_prefix(&format!("{prefix}/")).map(str::to_string)
            }
        })
        .chain(untracked)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}
