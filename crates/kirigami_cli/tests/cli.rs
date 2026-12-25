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

const OBSOLETE: &str =
    "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nSTART-OF-SELECTION.\n  MOVE a TO b.\n";
const FIXED: &str = "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nSTART-OF-SELECTION.\n  b = a.\n";
const ALL: &str = "extends = \"all\"\n";

#[test]
fn fix_writes_the_fixed_files() {
    let dir = project(&[("kirigami.toml", ALL), ("src/zr.prog.abap", OBSOLETE)]);
    let out = kirigami()
        .args(["fix", "--format", "compact"])
        .current_dir(dir.path())
        .assert()
        .code(0);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert_eq!(stderr, "kirigami: fixed 1 finding in 1 file\n");
    let text = std::fs::read_to_string(dir.path().join("src/zr.prog.abap")).unwrap();
    assert_eq!(text, FIXED);
    // a second run changes nothing
    let out = kirigami()
        .arg("fix")
        .current_dir(dir.path())
        .assert()
        .code(0);
    assert!(out.get_output().stderr.is_empty());
}

#[test]
fn fix_diff_prints_and_writes_nothing() {
    let dir = project(&[("kirigami.toml", ALL), ("src/zr.prog.abap", OBSOLETE)]);
    let out = stdout(kirigami().args(["fix", "--diff"]), dir.path(), 1);
    assert_eq!(
        out,
        "--- a/src/zr.prog.abap\n+++ b/src/zr.prog.abap\n@@ -2,4 +2,4 @@\n DATA a TYPE i.\n \
         DATA b TYPE i.\n START-OF-SELECTION.\n-  MOVE a TO b.\n+  b = a.\n"
    );
    let text = std::fs::read_to_string(dir.path().join("src/zr.prog.abap")).unwrap();
    assert_eq!(text, OBSOLETE);
}

#[test]
fn fix_from_stdin_writes_the_source_to_stdout() {
    let dir = project(&[("kirigami.toml", ALL)]);
    let out = kirigami()
        .args(["fix", "--stdin-filepath", "zr.prog.abap"])
        .current_dir(dir.path())
        .write_stdin(OBSOLETE)
        .assert()
        .code(0);
    assert_eq!(
        String::from_utf8(out.get_output().stdout.clone()).unwrap(),
        FIXED
    );
}

#[test]
fn github_format_writes_workflow_commands() {
    let dir = project(&[("src/zr.prog.abap", BROKEN)]);
    let out = stdout(kirigami().args(["--format", "github"]), dir.path(), 1);
    assert_eq!(
        out,
        "::error file=src/zr.prog.abap,line=2,col=14,endLine=2,endColumn=14,\
         title=kirigami parser_error::DATA statement: incomplete statement\n"
    );
}

#[test]
fn agent_format_names_the_next_step() {
    let dir = project(&[("kirigami.toml", ALL), ("src/zr.prog.abap", OBSOLETE)]);
    let out = stdout(kirigami().args(["--format", "agent"]), dir.path(), 0);
    assert_eq!(
        out,
        "src/zr.prog.abap:5:3: warning obsolete_statement: Statement \"MOVE\" is obsolete\n  \
         | MOVE a TO b.\n  next: Replace with an assignment (safe fix; `kirigami fix` applies it)\n\
         0 errors, 1 warning in 1 file\n"
    );
}

#[test]
fn strict_import_refuses_settings_it_cannot_honor() {
    // issue 153
    let json = r#"{"rules": {"line_length": {"length": 100}, "parser_702_chaining": true}}"#;
    let dir = project(&[("abaplint.json", json), ("src/zr.prog.abap", CLEAN)]);
    let out = kirigami()
        .args(["src", "--strict-import"])
        .current_dir(dir.path())
        .assert()
        .code(2);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("1 setting not imported (--strict-import)"),
        "{stderr}"
    );
    // nothing was written, so the next run refuses too
    assert!(!dir.path().join("kirigami.toml").exists());
    kirigami()
        .args(["--config", "abaplint.json", "--strict-import", "src"])
        .current_dir(dir.path())
        .assert()
        .code(2);
    kirigami()
        .args(["import", "--strict-import"])
        .current_dir(dir.path())
        .assert()
        .code(2);
    assert!(!dir.path().join("kirigami.toml").exists());
    // without the option, the same configuration only warns
    kirigami()
        .arg("src")
        .current_dir(dir.path())
        .assert()
        .code(0);
}

#[test]
fn import_writes_a_kirigami_toml_and_keeps_existing_files() {
    let dir = project(&[(
        "abaplint.json",
        r#"{"rules": {"line_length": {"length": 100}, "parser_702_chaining": true}}"#,
    )]);
    let out = kirigami()
        .arg("import")
        .current_dir(dir.path())
        .assert()
        .code(0);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("warning: not imported: 1 rules"),
        "{stderr}"
    );
    let toml = std::fs::read_to_string(dir.path().join("kirigami.toml")).unwrap();
    assert!(
        toml.contains("[rules.line_length]\nseverity = \"error\"\nlength = 100\n"),
        "{toml}"
    );
    // the result is a valid configuration
    std::fs::write(dir.path().join("zr.prog.abap"), CLEAN).unwrap();
    kirigami().current_dir(dir.path()).assert().code(0);
    // an existing file is kept without --force
    kirigami()
        .arg("import")
        .current_dir(dir.path())
        .assert()
        .code(2);
    kirigami()
        .args(["import", "--force"])
        .current_dir(dir.path())
        .assert()
        .code(0);
}

#[test]
fn mcp_answers_over_stdio() {
    let dir = project(&[("src/zr.prog.abap", BROKEN)]);
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"check","arguments":{}}}"#,
        "\n",
    );
    let out = kirigami()
        .arg("--mcp")
        .current_dir(dir.path())
        .write_stdin(input)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let lines: Vec<serde_json::Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).expect("JSON per line"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "kirigami");
    let text = lines[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("src/zr.prog.abap:2:14: error parser_error"),
        "{text}"
    );
}

fn lsp_frame(body: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

/// Both start commands of the language server: `--lsp` as the extension
/// passes it, and `--lsp --stdio` as vscode-languageclient builds it for
/// `TransportKind.stdio` (and other clients pass it too).
#[test]
fn lsp_starts_with_and_without_stdio() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}"#,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#,
        r#"{"jsonrpc":"2.0","method":"exit"}"#,
    ]
    .map(lsp_frame)
    .concat();
    for args in [&["--lsp"][..], &["--lsp", "--stdio"][..]] {
        let dir = project(&[]);
        let out = kirigami()
            .args(args)
            .current_dir(dir.path())
            .write_stdin(input.clone())
            .timeout(std::time::Duration::from_secs(10))
            .assert()
            .success();
        let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        assert!(
            stdout.contains(r#""name":"kirigami""#),
            "{args:?}: {stdout}"
        );
    }
}

#[test]
fn stdio_alone_is_rejected() {
    kirigami().arg("--stdio").assert().code(2);
}

const ABAPLINT_JSON: &str = r#"{
  "global": { "files": "/src/**/*.*" },
  "syntax": { "version": "v758", "errorNamespace": "^(Z|Y|LCL_|LIF_)" },
  "rules": {
    "keyword_case": { "style": "upper" },
    "line_length": { "length": 80 }
  }
}"#;

const DEMO_CLASS: &str = "CLASS zcl_demo DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    methods run.
ENDCLASS.

CLASS zcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_text TYPE string VALUE `this literal makes the line deliberately longer than eighty characters`.
  ENDMETHOD.
ENDCLASS.
";

#[test]
fn an_abaplint_json_without_kirigami_toml_is_imported() {
    // issue 124: the import writes a kirigami.toml beside it and uses it
    let dir = project(&[
        ("abaplint.json", ABAPLINT_JSON),
        ("src/zcl_demo.clas.abap", DEMO_CLASS),
    ]);
    let out = kirigami()
        .args(["--format", "compact"])
        .current_dir(dir.path())
        .assert()
        .code(1);
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(stdout.contains("keyword_case"), "{stdout}");
    assert!(stdout.contains("line_length"), "{stdout}");
    assert!(stderr.contains("imported"), "{stderr}");
    let toml = std::fs::read_to_string(dir.path().join("kirigami.toml")).unwrap();
    assert!(toml.contains("paths = [\"src\"]"), "{toml}");
    // the second run reads the written file and says nothing about the import
    let out = kirigami()
        .args(["--format", "compact"])
        .current_dir(dir.path())
        .assert()
        .code(1);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(!stderr.contains("imported"), "{stderr}");
}

#[test]
fn no_abaplint_config_keeps_the_default_profile() {
    let dir = project(&[
        ("abaplint.json", ABAPLINT_JSON),
        ("src/zcl_demo.clas.abap", DEMO_CLASS),
    ]);
    let out = stdout(
        kirigami().args(["--format", "compact", "--no-abaplint-config"]),
        dir.path(),
        0,
    );
    assert_eq!(out, "");
    assert!(!dir.path().join("kirigami.toml").exists());
}

#[test]
fn config_accepts_an_abaplint_json() {
    let dir = project(&[
        ("abaplint.json", ABAPLINT_JSON),
        ("src/zcl_demo.clas.abap", DEMO_CLASS),
    ]);
    let out = stdout(
        kirigami().args(["src", "--format", "compact", "--config", "abaplint.json"]),
        dir.path(),
        1,
    );
    assert!(out.contains("keyword_case"), "{out}");
    assert!(!dir.path().join("kirigami.toml").exists());
    let dir = project(&[("broken.json", "{"), ("src/zr.prog.abap", CLEAN)]);
    let out = kirigami()
        .args(["--config", "broken.json"])
        .current_dir(dir.path())
        .assert()
        .code(2);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(stderr.contains("kirigami import"), "{stderr}");
}

#[test]
fn model_writes_the_project_model() {
    let dir = project(&[("src/zr.prog.abap", CLEAN)]);
    let out = stdout(kirigami().args(["model", "--statements"]), dir.path(), 0);
    assert!(out.starts_with("{\n  \"version\": 1,"), "{out}");
    assert!(out.contains("\"name\": \"ZR\""), "{out}");
    assert!(out.contains("\"statements\""), "{out}");
}

#[test]
fn model_warns_about_an_unusable_cache_folder() {
    let dir = project(&[("src/zr.prog.abap", CLEAN), ("file", "")]);
    let plain = stdout(kirigami().arg("model"), dir.path(), 0);
    // a folder below a file cannot be created
    let out = kirigami()
        .args(["model", "--cache-dir", "file/cache"])
        .current_dir(dir.path())
        .assert()
        .code(0);
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("warning: cannot use the cache folder"),
        "{stderr}"
    );
    assert_eq!(
        String::from_utf8(out.get_output().stdout.clone()).unwrap(),
        plain
    );
    // a usable folder gives no warning and keeps no probe file
    let out = kirigami()
        .args(["model", "--cache-dir", "cache"])
        .current_dir(dir.path())
        .assert()
        .code(0);
    assert!(out.get_output().stderr.is_empty());
    let left = std::fs::read_dir(dir.path().join("cache")).unwrap();
    assert!(
        left.flatten()
            .all(|e| e.path().extension().is_some_and(|x| x == "json"))
    );
}

#[test]
fn model_with_changed_since_keeps_only_changed_objects() {
    let dir = project(&[
        ("src/zr.prog.abap", CLEAN),
        ("src/zs.prog.abap", "REPORT zs.\n"),
    ]);
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir.path())
            .status()
            .expect("git")
            .success();
        assert!(ok);
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "init"]);
    std::fs::write(
        dir.path().join("src/zs.prog.abap"),
        "REPORT zs.\nWRITE 1.\n",
    )
    .unwrap();
    let out = stdout(
        kirigami().args(["model", "--changed-since", "HEAD"]),
        dir.path(),
        0,
    );
    let model: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    let names: Vec<&str> = model["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .map(|o| o["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, ["ZS"]);
    assert_eq!(model["changed"]["since"], "HEAD");
}
