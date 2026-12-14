//! Git dependencies are fetched into a cache and read like folders (FR-06).

use kirigami_engine::{Config, Dependency, collect, deps};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .status()
        .expect("git runs")
        .success();
    assert!(ok, "git {args:?}");
}

/// A repository with one interface; returns its URL.
fn repository(dir: &Path) -> String {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/zif_dep.intf.abap"),
        "INTERFACE zif_dep PUBLIC.\n  METHODS run.\nENDINTERFACE.\n",
    )
    .unwrap();
    git(dir, &["init", "--quiet", "--initial-branch", "main"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "init"]);
    url(dir)
}

fn url(dir: &Path) -> String {
    let path = dir.display().to_string().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

#[test]
fn a_git_dependency_is_fetched_and_read() {
    let tmp = tempfile::tempdir().unwrap();
    let url = repository(&tmp.path().join("remote"));
    let toml = format!("[dependencies]\ndep = {{ git = \"{url}\" }}\n");
    let mut config = Config::from_toml(&toml, tmp.path()).unwrap();
    let cache = tmp.path().join("cache");
    let warnings = deps::resolve(&mut config, &cache);
    assert!(warnings.is_empty(), "{warnings:?}");
    let Dependency::Path { path, .. } = &config.dependencies[0] else {
        panic!("not resolved: {:?}", config.dependencies);
    };
    assert!(path.starts_with(&cache));
    let inputs = collect(&config, &[]).unwrap();
    assert_eq!(inputs.len(), 1);
    assert!(inputs[0].dependency);
    assert!(inputs[0].path.ends_with("src/zif_dep.intf.abap"));

    // a second run uses the cache, also when the remote is gone
    std::fs::remove_dir_all(tmp.path().join("remote")).unwrap();
    let mut again = Config::from_toml(&toml, tmp.path()).unwrap();
    assert!(deps::resolve(&mut again, &cache).is_empty());
    assert_eq!(collect(&again, &[]).unwrap().len(), 1);
}

#[test]
fn an_unreachable_dependency_is_skipped_with_a_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = url(&tmp.path().join("missing"));
    let toml = format!("[dependencies]\ndep = {{ git = \"{missing}\", rev = \"main\" }}\n");
    let mut config = Config::from_toml(&toml, tmp.path()).unwrap();
    let warnings = deps::resolve(&mut config, &tmp.path().join("cache"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("dependency `dep`: cannot fetch"));
    assert!(config.dependencies.is_empty());
}
