//! `cargo xtask bench`: the performance baseline (NFR-01, QS-1, QS-2).
//!
//! Measures on the corpus (or the project in `--path`):
//! - the `kirigami` binary per repository with profile `all`, start
//!   included, best of three, on all cores and on one thread;
//! - the same with the parity configuration (`clean`, the rules kirigami
//!   has) against the pinned abaplint (`tools/parity`), for the speedup;
//! - the editor case: the largest files of the largest repository changed
//!   one by one and checked against the registry of all files;
//! - the heap at its peak during a check, per line of code.
//!
//! The results are compared with `corpus/bench-baseline.toml` for the
//! operating system; a regression is a warning, not a failure, unless
//! `--strict`. `--write-baseline` stores the results as the new baseline.

use crate::corpus::{editor_case, inputs_in};
use crate::parity::{self, Target};
use crate::root;
use kirigami_engine::{Config, Input, check, import};
use peak_alloc::PeakAlloc;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Counts the bytes on the heap and their peak, for the memory figure.
#[global_allocator]
static HEAP: PeakAlloc = PeakAlloc;

const BASELINE: &str = "corpus/bench-baseline.toml";
/// How much worse than the baseline a figure may be before it is reported.
const TOLERANCE: f64 = 0.25;

#[derive(Default)]
pub struct Options {
    pub path: Option<String>,
    pub abaplint: bool,
    pub strict: bool,
    pub write_baseline: bool,
}

fn build() -> Result<PathBuf, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "--locked", "-p", "abap-kirigami"])
        .current_dir(root())
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err("cargo build of kirigami failed".into());
    }
    let exe = if cfg!(windows) {
        "kirigami.exe"
    } else {
        "kirigami"
    };
    Ok(root().join("target/release").join(exe))
}

fn lines(inputs: &[Input]) -> usize {
    inputs
        .iter()
        .filter(|i| !i.rel.ends_with(".xml"))
        .map(|i| i.bytes.iter().filter(|&&b| b == b'\n').count())
        .sum()
}

/// Best of three runs of the binary on the folders of a repository.
fn time_binary(bin: &Path, config: &Path, dirs: &[PathBuf], threads: Option<usize>) -> Duration {
    (0..3)
        .map(|_| {
            let mut cmd = Command::new(bin);
            cmd.arg("--config")
                .arg(config)
                .args(["--format", "compact", "--color", "never"]);
            if let Some(n) = threads {
                cmd.arg("--threads").arg(n.to_string());
            }
            cmd.args(dirs).stdout(Stdio::null()).stderr(Stdio::null());
            let start = Instant::now();
            let _ = cmd.status();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// The folders a repository's `include` patterns name (`src/**` → `src`).
fn dirs(t: &Target) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = t
        .include
        .iter()
        .map(|g| {
            let fixed: Vec<&str> = g.split('/').take_while(|p| !p.contains('*')).collect();
            t.dir.join(fixed.join("/"))
        })
        .collect();
    out.dedup();
    out
}

/// The peak heap of one check, beyond what was allocated before.
fn peak_heap(config: &Config, inputs: Vec<Input>) -> usize {
    let before = HEAP.current_usage();
    HEAP.reset_peak_usage();
    let report = check(config, inputs);
    let peak = HEAP.peak_usage();
    drop(report);
    peak.saturating_sub(before)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// The figures of a run, by name, as stored in the baseline.
type Figures = BTreeMap<String, f64>;

/// Whether a larger value of the figure is better.
fn larger_is_better(name: &str) -> bool {
    matches!(
        name,
        "lines_per_s" | "speedup_vs_abaplint" | "parallel_speedup"
    )
}

pub fn run(opts: Options) -> Result<(), String> {
    let bin = build()?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let abaplint_bin = if opts.abaplint {
        Some(parity::abaplint()?)
    } else {
        None
    };
    let parity_json = parity::abaplint_config()?;
    let imported = import(&parity_json.to_string()).map_err(|e| e.to_string())?;
    let out = root().join("target/bench");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let clean_file = out.join("clean.toml");
    let all_file = out.join("all.toml");
    std::fs::write(&clean_file, &imported.toml).map_err(|e| e.to_string())?;
    std::fs::write(&all_file, "extends = \"all\"\n").map_err(|e| e.to_string())?;
    let all = Config::from_toml("extends = \"all\"\n", &out).map_err(|e| e.to_string())?;

    println!(
        "{:<30} {:>8} {:>9} {:>9} {:>10} {:>8} {:>7}",
        "repository", "lines", "all (ms)", "clean", "abaplint", "speedup", "B/line"
    );
    let (mut total_lines, mut total_all, mut total_clean, mut total_abaplint) =
        (0usize, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut per_line = Vec::new();
    let mut repos = Vec::new();
    let mut largest: Option<(usize, Vec<PathBuf>)> = None;
    for t in parity::targets(opts.path.as_deref())? {
        let inputs = inputs_in(&t.dir, &t.include, &t.exclude)?;
        if inputs.is_empty() {
            return Err(format!(
                "no files for {}; run `cargo xtask corpus fetch`",
                t.name
            ));
        }
        let n = lines(&inputs);
        let dirs = dirs(&t);
        let time_all = time_binary(&bin, &all_file, &dirs, None);
        let time_clean = time_binary(&bin, &clean_file, &dirs, None);
        let time_a = match &abaplint_bin {
            Some(a) => Some(parity::run_abaplint(a, &t, &parity_json)?.1),
            None => None,
        };
        let heap = peak_heap(&all, inputs.clone());
        per_line.push(heap as f64 / n.max(1) as f64);
        println!(
            "{:<30} {n:>8} {:>9.0} {:>9.0} {:>10} {:>8} {:>7.0}",
            t.name,
            ms(time_all),
            ms(time_clean),
            time_a.map_or("-".into(), |d| format!("{:.0}", ms(d))),
            time_a.map_or("-".into(), |d| format!(
                "{:.0}x",
                d.as_secs_f64() / time_clean.as_secs_f64()
            )),
            heap as f64 / n.max(1) as f64
        );
        total_lines += n;
        total_all += time_all;
        total_clean += time_clean;
        total_abaplint += time_a.unwrap_or_default();
        if largest.as_ref().is_none_or(|(l, _)| n > *l) {
            largest = Some((n, dirs));
        }
        repos.push((t.name, inputs));
    }

    let mut figures = Figures::new();
    figures.insert("corpus_ms".into(), ms(total_all));
    figures.insert(
        "lines_per_s".into(),
        total_lines as f64 / total_all.as_secs_f64(),
    );
    if opts.abaplint {
        figures.insert(
            "speedup_vs_abaplint".into(),
            total_abaplint.as_secs_f64() / total_clean.as_secs_f64(),
        );
    }
    if let Some((_, dirs)) = &largest {
        let one = time_binary(&bin, &all_file, dirs, Some(1));
        let many = time_binary(&bin, &all_file, dirs, None);
        figures.insert(
            "parallel_speedup".into(),
            one.as_secs_f64() / many.as_secs_f64(),
        );
    }
    if let Some((median, max)) = editor_case(&repos, &all) {
        figures.insert("editor_median_ms".into(), ms(median));
        figures.insert("editor_max_ms".into(), ms(max));
    }
    let max_per_line = per_line.iter().copied().fold(0.0, f64::max);
    let min_per_line = per_line.iter().copied().fold(f64::MAX, f64::min);
    figures.insert("heap_bytes_per_line".into(), max_per_line);

    // the targets of NFR-01
    let per_50k = ms(total_all) * 50_000.0 / total_lines as f64;
    println!();
    println!(
        "{} lines in {:.0} ms with profile all, {:.0} lines/s, {threads} threads",
        total_lines,
        ms(total_all),
        figures["lines_per_s"]
    );
    let mut targets = vec![
        (
            "50,000 lines under 1 s (start included)",
            format!("{per_50k:.0} ms"),
            per_50k < 1000.0,
        ),
        (
            "memory linear in the code size",
            format!("{min_per_line:.0} to {max_per_line:.0} bytes per line"),
            max_per_line < 4.0 * min_per_line,
        ),
    ];
    if let Some(s) = figures.get("speedup_vs_abaplint") {
        targets.push((
            "at least 10x faster than abaplint",
            format!("{s:.0}x"),
            *s >= 10.0,
        ));
    }
    if let Some(m) = figures.get("editor_max_ms") {
        targets.push((
            "one file in the editor under 10 ms",
            format!("max {m:.1} ms"),
            *m < 10.0,
        ));
    }
    if let Some(p) = figures.get("parallel_speedup") {
        targets.push((
            "all cores are used",
            format!("{p:.1}x faster than one thread on {threads}"),
            threads == 1 || *p > 1.5,
        ));
    }
    for (what, value, ok) in &targets {
        println!("{} {what}: {value}", if *ok { "met " } else { "MISS" });
    }

    compare(&figures, &opts)
}

/// Compares the figures with the baseline of this operating system.
fn compare(figures: &Figures, opts: &Options) -> Result<(), String> {
    let os = std::env::consts::OS;
    let path = root().join(BASELINE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut all: BTreeMap<String, Figures> =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if opts.write_baseline {
        let rounded = figures
            .iter()
            .map(|(k, v)| (k.clone(), (v * 10.0).round() / 10.0))
            .collect();
        all.insert(os.to_string(), rounded);
        let header = "# Performance-Baseline von `cargo xtask bench` je Betriebssystem\n\
                      # (NFR-01). Zeiten in ms; `--write-baseline` schreibt die Werte neu.\n\n";
        let body = toml::to_string(&all).map_err(|e| e.to_string())?;
        std::fs::write(&path, format!("{header}{body}")).map_err(|e| e.to_string())?;
        println!("baseline for {os} written to {BASELINE}");
        return Ok(());
    }
    let Some(base) = all.get(os) else {
        println!("no baseline for {os} in {BASELINE}");
        return Ok(());
    };
    let mut worse = Vec::new();
    for (name, value) in figures {
        let Some(&b) = base.get(name) else { continue };
        let regressed = if larger_is_better(name) {
            *value < b * (1.0 - TOLERANCE)
        } else {
            *value > b * (1.0 + TOLERANCE)
        };
        println!(
            "{name:<22} {value:>10.1}  baseline {b:>10.1}{}",
            if regressed { "  worse" } else { "" }
        );
        if regressed {
            worse.push(format!("{name} {value:.1} (baseline {b:.1})"));
        }
    }
    if worse.is_empty() {
        return Ok(());
    }
    let message = format!(
        "slower than the baseline by more than {:.0} %: {}",
        TOLERANCE * 100.0,
        worse.join(", ")
    );
    if opts.strict {
        Err(message)
    } else {
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            println!("::warning title=Performance::{message}");
        } else {
            eprintln!("warning: {message}");
        }
        Ok(())
    }
}
