//! `kirigami import`: abaplint.json to kirigami.toml (FR-22).

use kirigami_engine::import::{exclude_pattern, snake_case, strip_json_comments};
use kirigami_engine::{Config, import};

const ABAPLINT: &str = r#"{
  // comments and trailing commas as abaplint allows them
  "global": {
    "files": "/src/**/*.*",
    "exclude": ["/src/generated/**"],
  },
  "dependencies": [
    { "url": "https://github.com/abaplint/deps", "folder": "/deps", "files": "/src/**/*.*" },
    { "folder": "/local" }
  ],
  "syntax": { "version": "v757", "errorNamespace": "^(Z|Y)" },
  "rules": {
    "line_length": { "length": 100, "severity": "Warning", "exclude": ["/src/legacy/", "zcl_old\\.clas\\.abap"] },
    "method_length": { "statements": 100, "unknownOption": 1 },
    "obsolete_statement": true,
    "sequential_blank": false,
    "keyword_case": true, /* not in kirigami */
  }
}"#;

#[test]
fn an_abaplint_configuration_is_translated() {
    let imported = import(ABAPLINT).unwrap();
    let config = Config::from_toml(&imported.toml, ".").unwrap();
    assert_eq!(config.settings.version.as_str(), "v757");
    assert_eq!(config.exclude, ["/src/generated/**"]);
    assert_eq!(config.dependencies.len(), 2);

    let ids: Vec<&str> = config.rules.iter().map(|r| r.entry.meta.id).collect();
    assert_eq!(
        ids,
        ["line_length", "method_length", "obsolete_statement"],
        "{}",
        imported.toml
    );
    let line_length = config.rule("line_length").unwrap();
    assert_eq!(line_length.severity.as_str(), "warning");
    assert_eq!(line_length.options["length"].as_integer(), Some(100));
    assert!(line_length.excludes("src/legacy/zr.prog.abap"));
    assert!(line_length.excludes("src/zcl_old.clas.abap"));
    assert!(!line_length.excludes("src/zcl_new.clas.abap"));
    // abaplint's default severity is error
    assert_eq!(
        config.rule("obsolete_statement").unwrap().severity.as_str(),
        "error"
    );

    let warnings = imported.warnings.join("\n");
    assert!(warnings.contains("syntax.errorNamespace"), "{warnings}");
    assert!(
        warnings.contains("rules.method_length.unknownOption = 1"),
        "{warnings}"
    );
    assert!(
        warnings.contains("1 rules that kirigami does not have yet"),
        "{warnings}"
    );
    assert!(
        imported.toml.contains("# keyword_case"),
        "{}",
        imported.toml
    );
}

#[test]
fn apply_unspecified_rules_extends_all() {
    let imported = import(r#"{"global": {"applyUnspecifiedRules": true}, "rules": {}}"#).unwrap();
    let config = Config::from_toml(&imported.toml, ".").unwrap();
    assert_eq!(config.rules.len(), kirigami_rules::all().len());
}

#[test]
fn cloud_and_old_versions() {
    let cloud = import(r#"{"syntax": {"version": "Cloud"}}"#).unwrap();
    let config = Config::from_toml(&cloud.toml, ".").unwrap();
    assert!(config.settings.cloud);
    let old = import(r#"{"syntax": {"version": "v702"}}"#).unwrap();
    let config = Config::from_toml(&old.toml, ".").unwrap();
    assert_eq!(config.settings.version.as_str(), "v750");
    assert_eq!(old.warnings.len(), 1);
}

#[test]
fn invalid_json_is_an_error() {
    assert!(import("{").is_err());
    assert!(import("[]").is_err());
}

#[test]
fn helpers() {
    assert_eq!(snake_case("maxIssuesPerFile"), "max_issues_per_file");
    assert_eq!(
        strip_json_comments("{\"a\": \"// no\", /* x */ \"b\": [1,],}"),
        "{\"a\": \"// no\",  \"b\": [1]}"
    );
    assert_eq!(
        exclude_pattern("/src/legacy/").as_deref(),
        Some("/src/legacy/**")
    );
    assert_eq!(
        exclude_pattern("zcl_x\\.clas\\.abap").as_deref(),
        Some("*zcl_x.clas.abap*")
    );
    assert_eq!(
        exclude_pattern("^/src/z.*\\.prog\\.abap$").as_deref(),
        Some("/src/z*.prog.abap")
    );
    assert_eq!(exclude_pattern("src/(a|b)/"), None);
}
