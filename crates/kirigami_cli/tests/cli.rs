use assert_cmd::Command;
use std::path::Path;

fn kirigami() -> Command {
    Command::cargo_bin("kirigami").expect("binary is built")
}

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for (path, text) in files {
        let p = dir.path().join(path);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        std::fs::write(p, text).expect("write");
    }
    dir
}

fn stdout(cmd: &mut Command, dir: &Path, code: i32) -> String {
    let out = cmd.current_dir(dir).assert().code(code);
    String::from_utf8(out.get_output().stdout.clone()).expect("UTF-8")
}

const BROKEN: &str = "REPORT zr.\nDATA foo TYPE.\n";
const CLEAN: &str = "REPORT zr.\nDATA foo TYPE i.\n";

#[test]
fn version_names_the_binary_and_version() {
    let out = kirigami().arg("--version").assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).expect("UTF-8");
    assert_eq!(
        stdout.trim(),
        format!("kirigami {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_succeeds() {
    kirigami().arg("--help").assert().success();
}

#[test]
fn without_findings_the_exit_code_is_0() {
    let dir = project(&[("src/zr.prog.abap", CLEAN)]);
    let out = stdout(&mut kirigami(), dir.path(), 0);
    assert_eq!(out, "0 errors, 0 warnings in 1 file\n");
}

#[test]
fn errors_give_exit_code_1_in_every_format() {
    let dir = project(&[("src/zr.prog.abap", BROKEN), ("README.md", "# x")]);
    let out = stdout(
        kirigami().args(["check", "--format", "compact"]),
        dir.path(),
        1,
    );
    assert_eq!(
        out,
        "src/zr.prog.abap:2:14: error parser_error DATA statement: incomplete statement\n"
    );
    let out = stdout(
        kirigami().args(["--format", "pretty", "--color", "never"]),
        dir.path(),
        1,
    );
    assert!(
        out.contains("error[parser_error]: DATA statement: incomplete statement"),
        "{out}"
    );
    assert!(out.contains("--> src/zr.prog.abap:2:14"), "{out}");
    let out = stdout(kirigami().args(["--format", "json"]), dir.path(), 1);
    let json: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(json["version"], 1);
    assert_eq!(json["summary"]["errors"], 1);
    assert_eq!(json["diagnostics"][0]["range"]["start"]["line"], 2);
    let out = stdout(kirigami().args(["--format", "sarif"]), dir.path(), 1);
    let sarif: serde_json::Value = serde_json::from_str(&out).expect("SARIF");
    assert_eq!(sarif["version"], "2.1.0");
    let result = &sarif["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "parser_error");
    assert_eq!(
        result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/zr.prog.abap"
    );
}

#[test]
fn the_configuration_is_found_in_parent_folders() {
    let dir = project(&[
        (
            "kirigami.toml",
            "[rules.parser_error]\nseverity = \"warning\"\n",
        ),
        ("src/zr.prog.abap", BROKEN),
    ]);
    let out = stdout(
        kirigami().args(["--format", "compact", "zr.prog.abap"]),
        &dir.path().join("src"),
        0,
    );
    assert!(out.contains(": warning parser_error"), "{out}");
}

#[test]
fn configuration_errors_give_exit_code_2() {
    let dir = project(&[("kirigami.toml", "[rules.no_such_rule]\n")]);
    let out = kirigami().current_dir(dir.path()).assert().code(2);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).expect("UTF-8");
    assert!(stderr.contains("unknown rule `no_such_rule`"), "{stderr}");
    kirigami()
        .current_dir(dir.path())
        .args(["missing/path"])
        .assert()
        .code(2);
}

#[test]
fn excluded_files_are_not_checked() {
    let dir = project(&[
        ("kirigami.toml", "exclude = [\"generated/\"]\n"),
        ("generated/zr.prog.abap", BROKEN),
        ("src/.hidden.prog.abap", BROKEN),
        (".gitignore", "ignored/\n"),
        ("ignored/zr.prog.abap", BROKEN),
        ("src/zr.prog.abap", CLEAN),
    ]);
    let out = stdout(&mut kirigami(), dir.path(), 0);
    assert_eq!(out, "0 errors, 0 warnings in 1 file\n");
}

#[test]
fn stdin_is_checked_under_the_given_path() {
    let dir = project(&[]);
    let out = kirigami()
        .current_dir(dir.path())
        .args([
            "--stdin-filepath",
            "src/zr.prog.abap",
            "--format",
            "compact",
        ])
        .write_stdin(BROKEN)
        .assert()
        .code(1);
    let out = String::from_utf8(out.get_output().stdout.clone()).expect("UTF-8");
    assert!(
        out.starts_with("src/zr.prog.abap:2:14: error parser_error"),
        "{out}"
    );
}

#[test]
fn rules_lists_and_documents_rules() {
    let dir = project(&[]);
    let out = stdout(kirigami().arg("rules"), dir.path(), 0);
    assert!(out.contains("parser_error"), "{out}");
    let out = stdout(kirigami().args(["rules", "parser_error"]), dir.path(), 0);
    assert!(out.starts_with("parser_error: Parser error"), "{out}");
    assert!(out.contains("[rules.parser_error]"), "{out}");
    kirigami()
        .current_dir(dir.path())
        .args(["rules", "nope"])
        .assert()
        .code(2);
}
