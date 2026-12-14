//! Fixtures per rule (NFR-05): every file under `tests/fixtures/<rule_id>/`
//! is checked with only that rule enabled, and the findings are compared
//! with the snapshot in `tests/fixtures/<rule_id>/snapshots/`. An optional
//! `kirigami.toml` in the folder sets the options of the rule; a file
//! `<fixture>.toml` next to a fixture replaces it for that fixture. A
//! sub-folder (other than `snapshots`) is one project: its files are
//! checked together, for rules that look across files.

use kirigami_engine::{Config, Input, check};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn config_for(id: &str, dir: &Path, file: &Path) -> Config {
    let own = file.with_file_name(format!(
        "{}.toml",
        file.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    ));
    let options = std::fs::read_to_string(own)
        .or_else(|_| std::fs::read_to_string(dir.join("kirigami.toml")))
        .unwrap_or_default();
    // settings before the first section, rule options after it
    let (settings, options) = match options.find("[rules.") {
        Some(i) => (options[..i].to_string(), options[i..].to_string()),
        None if options
            .lines()
            .any(|l| l.starts_with("version") || l.starts_with("cloud")) =>
        {
            (options.clone(), format!("[rules.{id}]\n"))
        }
        None => (String::new(), format!("[rules.{id}]\n{options}")),
    };
    let text = format!("extends = \"all\"\n{settings}\n{options}");
    let mut config = Config::from_toml(&text, dir).expect("fixture configuration is valid");
    config.rules.retain(|r| r.entry.meta.id == id);
    assert_eq!(config.rules.len(), 1, "rule {id} is enabled");
    config
}

/// The findings of a run as text: one line per finding, fixes below.
fn render(report: &kirigami_engine::Report) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        if report.files.len() > 1 {
            let _ = write!(out, "{} ", report.files[d.file].path);
        }
        let _ = writeln!(
            out,
            "{}:{}-{}:{} {} {}",
            d.start.line, d.start.column, d.end.line, d.end.column, d.rule, d.message
        );
        if let Some(fix) = &d.fix {
            let text = &report.files[d.file].text;
            let mut fixed = text.clone();
            let mut edits = fix.edits.clone();
            edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
            for e in edits {
                fixed.replace_range(e.span.range(), &e.replacement);
            }
            let kind = if fix.safe { "safe" } else { "unsafe" };
            let _ = writeln!(out, "  fix ({kind}): {}", fix.title);
            for line in diff(text, &fixed) {
                let _ = writeln!(out, "    {line}");
            }
        }
    }
    if out.is_empty() {
        out.push_str("no findings\n");
    }
    out
}

/// The lines that differ between two texts, as `-` and `+` lines.
fn diff(before: &str, after: &str) -> Vec<String> {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out = Vec::new();
    for l in &a[prefix..a.len() - suffix] {
        out.push(format!("-{l}"));
    }
    for l in &b[prefix..b.len() - suffix] {
        out.push(format!("+{l}"));
    }
    out
}

#[test]
fn every_rule_has_fixtures() {
    for e in kirigami_rules::all() {
        let dir = fixtures().join(e.meta.id);
        assert!(
            dir.is_dir(),
            "missing fixtures for {}: {}",
            e.meta.id,
            dir.display()
        );
    }
}

#[test]
fn fixtures_match_snapshots() {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .expect("tests/fixtures exists")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let id = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        assert!(
            kirigami_rules::find(&id).is_some(),
            "fixtures for unknown rule {id}"
        );
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("fixture folder is readable")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e != "toml"))
            .collect();
        files.sort();
        let mut projects: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("fixture folder is readable")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n != "snapshots"))
            .collect();
        projects.sort();
        assert!(
            !files.is_empty() || !projects.is_empty(),
            "no fixtures for {id}"
        );
        for project in projects {
            let name = project
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            let config = config_for(&id, &dir, &project);
            let mut inputs = Vec::new();
            let mut stack = vec![project.clone()];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d)
                    .expect("readable")
                    .filter_map(Result::ok)
                {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|e| e != "toml") {
                        let rel = p
                            .strip_prefix(&project)
                            .expect("inside the project")
                            .to_string_lossy()
                            .replace('\\', "/");
                        inputs.push(Input::new(rel, std::fs::read(&p).expect("readable")));
                    }
                }
            }
            let report = check(&config, inputs);
            let mut settings = insta::Settings::clone_current();
            settings.set_snapshot_path(dir.join("snapshots"));
            settings.set_prepend_module_to_snapshot(false);
            settings.set_omit_expression(true);
            settings.bind(|| insta::assert_snapshot!(name.clone(), render(&report)));
        }
        for file in files {
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            let config = config_for(&id, &dir, &file);
            let bytes = std::fs::read(&file).expect("fixture is readable");
            let report = check(&config, vec![Input::new(name.clone(), bytes)]);
            let mut settings = insta::Settings::clone_current();
            settings.set_snapshot_path(dir.join("snapshots"));
            settings.set_prepend_module_to_snapshot(false);
            settings.set_omit_expression(true);
            settings.set_input_file(&file);
            settings.bind(|| insta::assert_snapshot!(name.clone(), render(&report)));
        }
    }
}
