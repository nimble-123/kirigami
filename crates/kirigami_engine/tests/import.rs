//! `kirigami import`: abaplint.json to kirigami.toml (FR-22).

use kirigami_engine::import::{exclude_pattern, option_name, snake_case, strip_json_comments};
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
    "parser_702_chaining": true, /* not in kirigami */
  }
}"#;

#[test]
fn an_abaplint_configuration_is_translated() {
    let imported = import(ABAPLINT).unwrap();
    let config = Config::from_toml(&imported.toml, ".").unwrap();
    assert_eq!(config.settings.version.as_str(), "v757");
    assert_eq!(config.exclude, ["**/src/generated/**"]);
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
    assert!(!warnings.contains("syntax.errorNamespace"), "{warnings}");
    assert_eq!(config.settings.error_namespace.as_str(), "^(Z|Y)");
    assert!(
        warnings.contains("rules.method_length.unknownOption = 1"),
        "{warnings}"
    );
    assert!(
        warnings.contains("1 rules that kirigami does not have yet"),
        "{warnings}"
    );
    assert!(
        imported.toml.contains("# parser_702_chaining"),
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
fn an_object_replaces_the_defaults_as_in_abaplint() {
    // abaplint takes the object as the whole configuration of the rule: a
    // boolean option it leaves out is off
    let imported = import(
        r#"{"rules": {"method_length": {"statements": 25}, "obsolete_statement": {"refresh": true}}}"#,
    )
    .unwrap();
    let config = Config::from_toml(&imported.toml, ".").unwrap();
    let ml = &config.rule("method_length").unwrap().options;
    assert_eq!(
        ml["error_when_empty"].as_bool(),
        Some(false),
        "{}",
        imported.toml
    );
    assert_eq!(ml["check_forms"].as_bool(), Some(false));
    let os = &config.rule("obsolete_statement").unwrap().options;
    assert_ne!(os.get("refresh").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(os["compute"].as_bool(), Some(false));
    // `true` keeps the defaults
    let imported = import(r#"{"rules": {"method_length": true}}"#).unwrap();
    assert!(
        !imported.toml.contains("error_when_empty"),
        "{}",
        imported.toml
    );
}

#[test]
fn skip_generated_switches() {
    let imported = import(
        r#"{"global": {"skipGeneratedGatewayClasses": true, "skipGeneratedFunctionGroups": true}}"#,
    )
    .unwrap();
    let config = Config::from_toml(&imported.toml, ".").unwrap();
    let s = config.skip_generated;
    assert!(s.gateway_classes && s.function_groups, "{}", imported.toml);
    assert!(!s.persistent_classes && !s.proxy_classes && !s.proxy_interfaces && !s.bopf_interfaces);
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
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
        Some("**/src/legacy/**")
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

/// Options of abaplint 2.120.146 (`abaplint -d`) that kirigami does not
/// have: `rule.option`.
const NOT_IN_KIRIGAMI: &[&str] = &[];

#[test]
fn every_abaplint_option_maps_to_a_kirigami_option() {
    let text = include_str!("data/abaplint-2.120.146-default.json");
    let json: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut missing = Vec::new();
    for (id, conf) in json["rules"].as_object().unwrap() {
        let Some(entry) = kirigami_rules::find(id) else {
            continue;
        };
        let defaults = entry.defaults();
        let mut names: Vec<String> = defaults.keys().cloned().collect();
        for doc in entry.meta.options {
            names.extend(doc.name.split(',').map(|n| n.trim().to_string()));
        }
        for key in conf.as_object().into_iter().flatten().map(|(k, _)| k) {
            if matches!(key.as_str(), "severity" | "exclude") {
                continue;
            }
            let full = format!("{id}.{key}");
            if option_name(key, &names).is_none() && !NOT_IN_KIRIGAMI.contains(&full.as_str()) {
                missing.push(full);
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

fn load(json: &str) -> (Config, kirigami_engine::Imported) {
    let imported = import(json).unwrap();
    let config =
        Config::from_toml(&imported.toml, ".").unwrap_or_else(|e| panic!("{e}\n{}", imported.toml));
    (config, imported)
}

#[test]
fn syntax_version_in_all_its_forms() {
    // issue 125
    for (form, version, cloud, warned) in [
        (r#""v758""#, "v758", false, false),
        (r#""Cloud""#, "v816", true, false),
        (
            r#"{"release": "v758", "language": "Normal"}"#,
            "v758",
            false,
            false,
        ),
        (
            r#"{"release": "v816", "language": "Cloud"}"#,
            "v816",
            true,
            false,
        ),
        (r#""Newest""#, "v816", false, true),
        (
            r#"{"release": "v916", "language": "Cloud"}"#,
            "v816",
            true,
            true,
        ),
        (r#""v702""#, "v750", false, true),
    ] {
        let (config, imported) = load(&format!(r#"{{"syntax": {{"version": {form}}}}}"#));
        assert_eq!(
            config.settings.version.as_str(),
            version,
            "{form}\n{}",
            imported.toml
        );
        assert_eq!(config.settings.cloud, cloud, "{form}");
        assert_eq!(
            !imported.warnings.is_empty(),
            warned,
            "{form}: {:?}",
            imported.warnings
        );
    }
    let (_, imported) = load(r#"{"syntax": {"version": "x123"}}"#);
    assert!(
        imported.warnings[0].contains("syntax.version = x123"),
        "{:?}",
        imported.warnings
    );
    let (_, imported) = load(r#"{"syntax": {"version": 7}}"#);
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
}

#[test]
fn object_naming_keeps_its_patterns() {
    // issues 126 and 127
    let (config, imported) = load(
        r#"{"rules": {"object_naming": {"patternKind": "required", "ignoreNames": ["ZCL_OLD"],
            "ignorePatterns": ["^ZCL_TMP"], "clas": "^ZCL_X_", "intf": "^ZIF_X_"}}}"#,
    );
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
    let options = &config.rule("object_naming").unwrap().options;
    assert_eq!(options["clas"].as_str(), Some("^ZCL_X_"));
    assert_eq!(options["intf"].as_str(), Some("^ZIF_X_"));
    assert_eq!(options["ignore_names"].as_array().map(Vec::len), Some(1));
    // abaplint checks no type without patterns
    let (config, imported) = load(r#"{"rules": {"object_naming": {"patternKind": "required"}}}"#);
    assert!(config.rule("object_naming").is_none(), "{}", imported.toml);
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
}

#[test]
fn object_naming_imports_every_abaplint_object_type() {
    // issue 153
    let (config, imported) = load(
        r#"{"rules": {"object_naming": {"patternKind": "required", "ddls": "^Z[IRC]_",
            "bdef": "^Z[IRC]_", "srvb": "^Z(UI|API)_", "devc": "^Z", "chdo": "^Z", "aplo": "^Z"}}}"#,
    );
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
    let options = &config.rule("object_naming").unwrap().options;
    for t in ["ddls", "bdef", "srvb", "devc", "chdo", "aplo"] {
        assert!(options.contains_key(t), "{t}: {}", imported.toml);
    }
    // abaplint looks a pattern up by the type in lower case
    let (_, imported) = load(r#"{"rules": {"object_naming": {"DDLS": "^Z", "prog": "^Z"}}}"#);
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
    assert!(
        imported.warnings[0].contains("lower case"),
        "{:?}",
        imported.warnings
    );
    // a key that is no object type is still reported
    let (_, imported) = load(r#"{"rules": {"object_naming": {"zzzz": "^Z", "prog": "^Z"}}}"#);
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
}

#[test]
fn global_excludes_no_issues_and_files() {
    // issues 128, 129 and 124
    let (config, imported) = load(
        r#"{"global": {"files": "/src/**/*.*",
            "exclude": ["/src/zcl_generated\\.", "\\.sush\\.xml$", "/src/(a|b)/"],
            "noIssues": ["/zlegacy\\.fugr\\."]}}"#,
    );
    assert_eq!(config.paths, ["src"]);
    assert_eq!(
        config.exclude,
        ["**/src/zcl_generated.*", "*.sush.xml"],
        "{}",
        imported.toml
    );
    assert!(config.excludes("src/zcl_generated.clas.abap", false));
    assert!(config.excludes("src/zfoo.sush.xml", false));
    assert!(!config.excludes("src/zcl_kept.clas.abap", false));
    assert!(config.reports_nothing("src/zlegacy.fugr.lzlegacyu01.abap"));
    assert!(!config.reports_nothing("src/zother.fugr.lzotheru01.abap"));
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
    assert!(imported.warnings[0].contains("(a|b)"));
    let (config, imported) = load(r#"{"global": {"files": "/src/**/*.abap"}}"#);
    assert_eq!(config.paths, ["src"]);
    assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
    let (config, _) = load(r#"{"global": {"files": "/**/*.*"}}"#);
    assert!(config.paths.is_empty());
}

#[test]
fn options_with_acronyms() {
    // issue 131
    let (config, imported) = load(
        r#"{"rules": {"obsolete_statement": {"refresh": true, "exitFromSQL": true, "sortByFS": true}}}"#,
    );
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
    let options = &config.rule("obsolete_statement").unwrap().options;
    assert_ne!(
        options.get("exit_from_sql").and_then(|v| v.as_bool()),
        Some(false),
        "{}",
        imported.toml
    );
    assert_ne!(
        options.get("sort_by_fs").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(snake_case("exitFromSQL"), "exit_from_sql");
    assert_eq!(snake_case("sortByFS"), "sort_by_fs");
    assert_eq!(
        snake_case("skipGeneratedBOPFInterfaces"),
        "skip_generated_bopf_interfaces"
    );
}

#[test]
fn options_abaplint_leaves_unset() {
    // issue 130: a rule object without a number option
    let (config, imported) = load(
        r#"{"rules": {"reduce_procedural_code": {"severity": "Warning"}, "line_length": {"severity": "Error"}}}"#,
    );
    let warnings = imported.warnings.join("\n");
    for (rule, option) in [
        ("reduce_procedural_code", "maxStatements"),
        ("line_length", "length"),
    ] {
        let off = config.rule(rule).is_none();
        assert!(
            off || warnings.contains(&format!("rules.{rule}.{option}")),
            "{rule}: {warnings}\n{}",
            imported.toml
        );
        assert!(warnings.contains(rule), "{warnings}");
    }
}

#[test]
fn check_syntax_is_named() {
    // issue 132
    let (_, imported) = load(r#"{"rules": {"check_syntax": true}}"#);
    assert!(
        imported
            .warnings
            .iter()
            .any(|w| w.contains("check_syntax") && w.contains("abaplint")),
        "{:?}",
        imported.warnings
    );
}
