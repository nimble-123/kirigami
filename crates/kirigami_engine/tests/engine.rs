//! Engine behavior: configuration, profiles, determinism, failing rules,
//! suppression and exclusions.

use abap_syntax::{Severity, Span};
use kirigami_engine::{ActiveRule, Config, Format, INTERNAL_ERROR, Input, Profile, check, render};
use kirigami_parser::abap::ast::Statement;
use kirigami_rules::{Context, Group, Interests, Meta, Rule, RuleEntry};
use serde::{Deserialize, Serialize};

const BROKEN: &str = "REPORT zr.\nDATA foo TYPE.\n";

fn input(path: &str, text: &str) -> Input {
    Input::new(path, text.as_bytes().to_vec())
}

#[test]
fn without_configuration_the_recommended_profile_applies() {
    let config = Config::default_for(".");
    assert_eq!(config.profile, Profile::Recommended);
    let ids: Vec<&str> = config.rules.iter().map(|r| r.entry.meta.id).collect();
    let expected: Vec<String> = Profile::Recommended.rules().into_keys().collect();
    assert_eq!(ids, expected);
}

#[test]
fn profile_all_enables_every_rule() {
    let config = Config::from_toml("extends = \"all\"", ".").unwrap();
    assert_eq!(config.rules.len(), kirigami_rules::all().len());
}

#[test]
fn profiles_name_only_known_rules() {
    for p in Profile::ALL {
        for (id, options) in p.rules() {
            let entry = kirigami_rules::find(&id)
                .unwrap_or_else(|| panic!("profile {} names unknown rule {id}", p.as_str()));
            let mut options = options.clone();
            options.remove("severity");
            options.remove("enabled");
            entry
                .build(options)
                .unwrap_or_else(|e| panic!("profile {}: rules.{id}: {e}", p.as_str()));
        }
    }
}

#[test]
fn unknown_keys_and_rules_are_errors() {
    let e = Config::from_toml("extend = \"all\"", ".").unwrap_err();
    assert!(e.message.contains("unknown field `extend`"), "{e}");
    let e = Config::from_toml("[rules.parser_eror]", ".").unwrap_err();
    assert_eq!(
        e.message,
        "unknown rule `parser_eror`, did you mean `parser_error`?"
    );
    let e = Config::from_toml("[rules.parser_error]\nfoo = 1", ".").unwrap_err();
    assert!(e.message.starts_with("rules.parser_error:"), "{e}");
    let e = Config::from_toml("extends = \"strict\"", ".").unwrap_err();
    assert!(e.message.contains("unknown profile `strict`"), "{e}");
    let e = Config::from_toml("version = \"v700\"", ".").unwrap_err();
    assert!(e.message.contains("unknown version `v700`"), "{e}");
}

#[test]
fn rules_can_be_disabled_and_get_another_severity() {
    let config = Config::from_toml("[rules.parser_error]\nenabled = false", ".").unwrap();
    assert!(config.rule("parser_error").is_none());
    let config = Config::from_toml("[rules.parser_error]\nseverity = \"info\"", ".").unwrap();
    let report = check(&config, vec![input("zr.prog.abap", BROKEN)]);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].severity, Severity::Info);
}

#[test]
fn rule_exclusions_drop_findings_of_matching_files() {
    let config = Config::from_toml("[rules.parser_error]\nexclude = [\"legacy/**\"]", ".").unwrap();
    let report = check(
        &config,
        vec![
            input("legacy/zr.prog.abap", BROKEN),
            input("src/zr.prog.abap", BROKEN),
        ],
    );
    let paths: Vec<&str> = report
        .diagnostics
        .iter()
        .map(|d| report.files[d.file].path.as_str())
        .collect();
    assert_eq!(paths, ["src/zr.prog.abap"]);
}

#[test]
fn global_exclusions_match_files_and_folders() {
    let config = Config::from_toml("exclude = [\"generated/\", \"*.prog.abap\"]", ".").unwrap();
    assert!(config.excludes("generated", true));
    assert!(config.excludes("generated/zcl_a.clas.abap", false));
    assert!(config.excludes("src/zr.prog.abap", false));
    assert!(!config.excludes("src/zcl_a.clas.abap", false));
}

#[test]
fn runs_are_deterministic() {
    let inputs: Vec<Input> = (0..50)
        .map(|i| input(&format!("z{i:02}.prog.abap"), BROKEN))
        .rev()
        .collect();
    let config = Config::from_toml("extends = \"all\"", ".").unwrap();
    let first = check(&config, inputs.clone());
    let second = check(&config, inputs);
    assert_eq!(first, second);
    assert_eq!(first.files[0].path, "z00.prog.abap");
    let a = render(Format::Json, &first, &config, false);
    let b = render(Format::Json, &second, &config, false);
    assert_eq!(a, b);
}

#[test]
fn dependencies_are_not_checked() {
    let config = Config::default_for(".");
    let mut dep = input("deps/zr.prog.abap", BROKEN);
    dep.dependency = true;
    let report = check(
        &config,
        vec![dep, input("zr2.prog.abap", "REPORT zr2.\nWRITE 'x'.\n")],
    );
    assert_eq!(report.files.len(), 1);
    assert!(report.diagnostics.is_empty());
}

#[test]
fn generated_objects_are_skipped() {
    // a broken source in every object, so a check of it shows
    let files = || {
        vec![
            input(
                "src/zcl_gw_mpc.clas.abap",
                "CLASS zcl_gw_mpc DEFINITION INHERITING FROM /iwbep/cl_mgw_push_abs_model.\nENDCLASS.\nDATA foo TYPE.\n",
            ),
            input("src/zcl_pers.clas.abap", BROKEN),
            input(
                "src/zcl_pers.clas.xml",
                "<VSEOCLASS><CATEGORY>10</CATEGORY></VSEOCLASS>",
            ),
            input("src/zcl_proxy.clas.abap", BROKEN),
            input(
                "src/zcl_proxy.clas.xml",
                "<VSEOCLASS><CLSPROXY>X</CLSPROXY></VSEOCLASS>",
            ),
            input("src/zfg_view.fugr.lzfg_viewf00.abap", BROKEN),
            input(
                "src/zv_view.tobj.xml",
                "<TVDIR><AREA>ZFG_VIEW</AREA></TVDIR>",
            ),
            input("src/zcl_own.clas.abap", BROKEN),
        ]
    };
    let paths = |r: &kirigami_engine::Report| -> Vec<String> {
        let mut p: Vec<String> = r
            .diagnostics
            .iter()
            .map(|d| r.files[d.file].path.clone())
            // the XML fragments themselves are not consistent metadata
            .filter(|p| p.ends_with(".abap"))
            .collect();
        p.dedup();
        p
    };
    let report = check(&Config::default_for("."), files());
    assert_eq!(paths(&report), ["src/zcl_own.clas.abap"]);

    let config = Config::from_toml(
        "[skip_generated]\ngateway_classes = false\npersistent_classes = false\nfunction_groups = false\nproxy_classes = false\n",
        ".",
    )
    .unwrap();
    assert_eq!(paths(&check(&config, files())).len(), 5);
}

static PANIC_META: Meta = Meta {
    id: "test_panics",
    title: "Panics",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Default, Serialize, Deserialize)]
struct Panics {}

impl Rule for Panics {
    fn meta(&self) -> &'static Meta {
        &PANIC_META
    }
    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }
    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        cx.report(Span::empty(0), "before the panic");
        if stmt.keywords() == "WRITE" {
            panic!("boom");
        }
    }
}

static PRAGMA_META: Meta = Meta {
    id: "test_every_statement",
    title: "Every statement",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "",
    bad_example: "",
    good_example: "",
    pragma: Some("NEEDED"),
    pseudo_comment: Some("NEEDED"),
    options: &[],
};

#[derive(Debug, Default, Serialize, Deserialize)]
struct EveryStatement {}

impl Rule for EveryStatement {
    fn meta(&self) -> &'static Meta {
        &PRAGMA_META
    }
    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }
    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        cx.report(kirigami_rules::util::statement_span(stmt), stmt.keywords());
    }
}

fn with_rule<T: Rule + Default + Serialize + for<'de> Deserialize<'de>>() -> Config {
    let mut config = Config::from_toml("", ".").unwrap();
    config.rules.clear();
    let entry: &'static RuleEntry = Box::leak(Box::new(RuleEntry::of::<T>()));
    config.rules.push(ActiveRule::new(
        entry,
        Box::new(T::default()),
        entry.meta.severity,
    ));
    config
}

#[test]
fn a_failing_rule_becomes_an_internal_error() {
    let config = with_rule::<Panics>();
    let report = check(
        &config,
        vec![
            input("za.prog.abap", "DATA a TYPE i.\nWRITE a.\nCLEAR a.\n"),
            input("zb.prog.abap", "CLEAR a.\n"),
        ],
    );
    let found: Vec<(&str, &str, &str)> = report
        .diagnostics
        .iter()
        .map(|d| {
            (
                report.files[d.file].path.as_str(),
                d.rule,
                d.message.as_str(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "za.prog.abap",
                INTERNAL_ERROR,
                "rule `test_panics` failed on this file and was skipped: boom"
            ),
            ("za.prog.abap", "test_panics", "before the panic"),
            ("zb.prog.abap", "test_panics", "before the panic"),
        ]
    );
}

#[test]
fn pragmas_and_pseudo_comments_suppress_findings() {
    let config = with_rule::<EveryStatement>();
    let src = "DATA a TYPE i ##NEEDED.\n\
               DATA b TYPE i. \"#EC NEEDED\n\
               DATA: c TYPE i,\n      d TYPE i.\n\
               DATA ##NEEDED: e TYPE i,\n      f TYPE i.\n\
               CLEAR a ##OTHER.\n";
    let report = check(&config, vec![input("zr.prog.abap", src)]);
    let lines: Vec<u32> = report.diagnostics.iter().map(|d| d.start.line).collect();
    assert_eq!(lines, [3, 3, 7]);
}

#[test]
fn a_workspace_update_changes_what_other_files_see() {
    let config = Config::from_toml("[rules.implement_methods]\n", ".").unwrap();
    let class = "CLASS zcl_a DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    INTERFACES zif_a.\nENDCLASS.\nCLASS zcl_a IMPLEMENTATION.\nENDCLASS.\n";
    let mut w = kirigami_engine::Workspace::new(vec![
        input("zcl_a.clas.abap", class),
        input(
            "zif_a.intf.abap",
            "INTERFACE zif_a PUBLIC.\nENDINTERFACE.\n",
        ),
    ]);
    let only = ["zcl_a.clas.abap".to_string()];
    assert!(w.check(&config, Some(&only)).diagnostics.is_empty());
    // the interface gains a method: the class misses it without being changed
    w.update(input(
        "zif_a.intf.abap",
        "INTERFACE zif_a PUBLIC.\n  METHODS run.\nENDINTERFACE.\n",
    ));
    let report = w.check(&config, Some(&only));
    assert_eq!(report.diagnostics.len(), 1, "{:?}", report.diagnostics);
    // a new file is known too, a removed one forgotten
    w.update(input(
        "zcl_b.clas.abap",
        "CLASS zcl_b DEFINITION PUBLIC.\nENDCLASS.\nCLASS zcl_b IMPLEMENTATION.\nENDCLASS.\n",
    ));
    w.remove("zif_a.intf.abap");
    assert!(w.check(&config, Some(&only)).diagnostics.is_empty());
}

#[test]
fn findings_in_macro_expansions_are_reported_at_the_call() {
    let config = Config::from_toml(
        "[rules.preferred_compare_operator]\n[rules.line_length]\nlength = 30\n",
        ".",
    )
    .unwrap();
    let src = "REPORT zr.\nDEFINE check.\n  IF &1 EQ 1.\n  ENDIF.\nEND-OF-DEFINITION.\nDATA x TYPE i.\ncheck x.\nIF x EQ 2.\nENDIF.\n";
    let report = check(&config, vec![input("zr.prog.abap", src)]);
    let found: Vec<(&str, u32, &str)> = report
        .diagnostics
        .iter()
        .map(|d| (d.rule, d.start.line, &src[d.span.range()]))
        .collect();
    // the body is checked at the call, the comparison after it where it is;
    // the expansion's lines are no lines of the source
    assert_eq!(
        found,
        vec![
            ("preferred_compare_operator", 7, "check x"),
            ("preferred_compare_operator", 8, "EQ"),
        ]
    );
    let call = report
        .diagnostics
        .iter()
        .find(|d| d.start.line == 7)
        .unwrap();
    assert!(call.fix.is_none());
    let after = report
        .diagnostics
        .iter()
        .find(|d| d.start.line == 8)
        .unwrap();
    let fix = after
        .fix
        .as_ref()
        .expect("the fix outside the expansion stays");
    assert_eq!(&src[fix.edits[0].span.range()], "EQ");
}

#[test]
fn fingerprints_survive_lines_inserted_above() {
    let config = Config::from_toml("[rules.keyword_case]\n", ".").unwrap();
    let src = "REPORT zr.\ndata a TYPE i.\ndata b TYPE i.\n";
    let moved = "REPORT zr.\n\n\n* comment\ndata a TYPE i.\ndata b TYPE i.\n";
    let prints = |text: &str| {
        let report = check(&config, vec![input("zr.prog.abap", text)]);
        assert!(report.diagnostics.len() >= 2, "{:?}", report.diagnostics);
        kirigami_engine::report::fingerprints(&report)
    };
    let before = prints(src);
    assert_eq!(before, prints(moved));
    // findings on different lines differ
    assert_ne!(before[0], before[1]);
    let json = render(
        Format::Json,
        &check(&config, vec![input("zr.prog.abap", src)]),
        &config,
        false,
    );
    assert!(
        json.contains(&format!("\"fingerprint\": \"{}\"", before[0])),
        "{json}"
    );
    let sarif = render(
        Format::Sarif,
        &check(&config, vec![input("zr.prog.abap", src)]),
        &config,
        false,
    );
    assert!(sarif.contains("\"kirigami/v1\""), "{sarif}");
}

#[test]
fn the_abaplint_format_has_abaplints_shape() {
    let config = Config::from_toml("[rules.keyword_case]\n", ".").unwrap();
    let report = check(
        &config,
        vec![input("zr.prog.abap", "REPORT zr.\ndata a TYPE i.\n")],
    );
    let out = render(Format::Abaplint, &report, &config, false);
    let issues: serde_json::Value = serde_json::from_str(&out).unwrap();
    let first = &issues[0];
    assert_eq!(first["key"], "keyword_case");
    assert_eq!(first["file"], "zr.prog.abap");
    assert_eq!(first["start"]["row"], 2);
    assert_eq!(first["start"]["col"], 1);
    assert_eq!(first["severity"], "Warning");
}

#[test]
fn no_issues_files_are_indexed_but_report_nothing() {
    let config = Config::from_toml(
        "no_issues = [\"src/zlegacy.fugr.*\"]\n[rules.keyword_case]\n",
        ".",
    )
    .unwrap();
    let a = input(
        "src/zlegacy.fugr.lzlegacyu01.abap",
        "FUNCTION zlegacy_get.\n  data lv type i.\nENDFUNCTION.\n",
    );
    let b = input("src/zr.prog.abap", "REPORT zr.\ndata a TYPE i.\n");
    let report = check(&config, vec![a, b]);
    let paths: Vec<&str> = report
        .diagnostics
        .iter()
        .map(|d| report.files[d.file].path.as_str())
        .collect();
    assert_eq!(paths, ["src/zr.prog.abap"]);
}
