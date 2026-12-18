//! `kirigami model` (FR-36): the model of the demo project in
//! `tests/model` and the acceptance criteria of its parts.

use kirigami_engine::model::{self, Catalog, Model, ModelOptions, render, statements};
use kirigami_engine::{Config, Input, check, collect};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn demo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model")
}

fn demo() -> (Config, Vec<Input>) {
    let dir = demo_dir();
    let config = Config::load(&dir.join("kirigami.toml")).unwrap();
    let inputs = collect(&config, &[dir.join("src")]).unwrap();
    (config, inputs)
}

fn demo_options(config: &Config) -> ModelOptions {
    ModelOptions {
        statements: true,
        root_package: Some("ZMDL".into()),
        catalog: Some(Catalog::load(&config.root.join(config.catalog.as_ref().unwrap())).unwrap()),
        catalog_path: Some("catalog.json".into()),
        ..ModelOptions::default()
    }
}

fn demo_model() -> Value {
    let (config, inputs) = demo();
    let m = model::model(&config, inputs, &demo_options(&config));
    serde_json::from_str(&render(&m)).unwrap()
}

fn object<'a>(m: &'a Value, ty: &str, name: &str) -> &'a Value {
    m["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["type"] == ty && o["name"] == name)
        .unwrap_or_else(|| panic!("no object {ty} {name}"))
}

fn procedure<'a>(o: &'a Value, name: &str) -> &'a Value {
    o["procedures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no procedure {name}"))
}

fn references(m: &Value) -> &Vec<Value> {
    m["references"].as_array().unwrap()
}

#[test]
fn the_demo_model_is_stable() {
    let (config, inputs) = demo();
    let text = render(&model::model(&config, inputs, &demo_options(&config)));
    // The tool version changes with every release; keep it out of the snapshot.
    let version = format!("\"kirigami\": \"{}\"", kirigami_engine::report::VERSION);
    assert!(text.contains(&version), "the model names the tool version");
    let text = text.replace(&version, "\"kirigami\": \"[version]\"");
    insta::assert_snapshot!("demo_model", text);
}

#[test]
fn the_same_input_gives_the_same_bytes() {
    let (config, inputs) = demo();
    let options = demo_options(&config);
    let a = render(&model::model(&config, inputs.clone(), &options));
    let mut reversed = inputs;
    reversed.reverse();
    let b = render(&model::model(&config, reversed, &options));
    assert_eq!(a, b);
}

#[test]
fn a_broken_statement_is_counted_and_no_configuration_is_needed() {
    let config = Config::default_for(".");
    let src = "REPORT zr.\nDATA foo TYPE.\nWRITE 'x'.\n* comment\n\n";
    let m = model::model(
        &config,
        vec![Input::new("zr.prog.abap", src)],
        &ModelOptions {
            statements: true,
            ..ModelOptions::default()
        },
    );
    let o = &m.objects[0];
    assert_eq!(o.statements, 3);
    assert_eq!(o.parse_errors, 1);
    assert_eq!((o.lines.code, o.lines.comment, o.lines.blank), (3, 1, 1));
    assert_eq!(m.totals.statements, 3);
    assert_eq!(m.syntax_version.source, "default");
    assert_eq!(m.statements.as_ref().unwrap()[0].statements.len(), 3);
}

#[test]
fn objects_carry_packages_sizes_and_the_syntax_version() {
    let m = demo_model();
    assert_eq!(m["version"], 1);
    assert_eq!(m["syntax_version"]["version"], "v758");
    assert_eq!(m["syntax_version"]["source"], "config");
    let packages = m["packages"].as_array().unwrap();
    assert_eq!(packages[0]["name"], "ZMDL");
    assert_eq!(packages[1]["name"], "ZMDL_SUB");
    assert_eq!(packages[1]["parent"], "src");
    let helper = object(&m, "CLAS", "ZCL_MDL_HELPER");
    assert_eq!(helper["package"], "src/sub");
    assert_eq!(helper["methods"], 3);
    let report = object(&m, "PROG", "ZMDL_REPORT");
    assert_eq!(report["forms"], 1);
    assert_eq!(report["parse_errors"], 1);
    // packages are not objects
    assert!(
        m["objects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["type"] != "DEVC")
    );
}

#[test]
fn the_statement_stream_counts_what_the_objects_count() {
    let m = demo_model();
    for o in m["objects"].as_array().unwrap() {
        let stream: usize = m["statements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| o["files"].as_array().unwrap().contains(&f["file"]))
            .map(|f| f["statements"].as_array().unwrap().len())
            .sum();
        assert_eq!(
            stream as u64,
            o["statements"].as_u64().unwrap(),
            "{}",
            o["name"]
        );
    }
}

#[test]
fn macro_calls_list_the_kinds_of_their_expansion() {
    let m = demo_model();
    let report = m["statements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["file"] == "src/zmdl_report.prog.abap")
        .unwrap();
    let call = report["statements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "MacroCall")
        .unwrap();
    assert_eq!(call["expansion"], serde_json::json!(["Write"]));
    assert_eq!(call["text"], "_log 'start'.");
}

#[test]
fn select_loops_have_their_own_kind() {
    let config = Config::default_for(".");
    let src = "REPORT zr.\nSELECT * FROM t000 INTO @DATA(r).\nENDSELECT.\nSELECT * FROM t000 INTO TABLE @DATA(t).\n";
    let m = model::model(
        &config,
        vec![Input::new("zr.prog.abap", src)],
        &ModelOptions {
            statements: true,
            ..ModelOptions::default()
        },
    );
    let kinds: Vec<&str> = m.statements.as_ref().unwrap()[0]
        .statements
        .iter()
        .map(|s| s.kind.as_str())
        .collect();
    assert_eq!(kinds, ["Report", "SelectLoop", "EndSelect", "Select"]);
}

#[test]
fn the_statement_kinds_are_documented() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/model/statement-kinds.md");
    // Git may check the file out with CRLF line ends (Windows)
    let doc = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let table = statements::kind_table();
    let begin = "<!-- kinds:begin -->\n";
    let end = "<!-- kinds:end -->";
    let (Some(a), Some(b)) = (doc.find(begin), doc.find(end)) else {
        panic!("{} lacks the kind markers", path.display());
    };
    let current = &doc[a + begin.len()..b];
    if current != table {
        if std::env::var_os("UPDATE_DOCS").is_some() {
            let new = format!("{}{table}{}", &doc[..a + begin.len()], &doc[b..]);
            std::fs::write(&path, new).unwrap();
        } else {
            panic!("docs/model/statement-kinds.md is out of date; run with UPDATE_DOCS=1");
        }
    }
    for k in statements::kind_names() {
        assert!(table.contains(&format!("`{k}`")), "{k}");
    }
}

fn find_ref<'a>(m: &'a Value, edge: &str, name: &str) -> &'a Value {
    references(m)
        .iter()
        .find(|r| r["edge"] == edge && r["to"]["name"] == name)
        .unwrap_or_else(|| panic!("no {edge} to {name}"))
}

#[test]
fn every_edge_kind_is_found() {
    let m = demo_model();
    let edges: std::collections::BTreeSet<&str> = references(&m)
        .iter()
        .map(|r| r["edge"].as_str().unwrap())
        .collect();
    for e in [
        "inherits",
        "implements",
        "uses_type",
        "calls_static",
        "calls_instance",
        "calls_function",
        "calls_form",
        "rfc",
        "creates",
        "submit",
        "call_transaction",
        "db_read",
        "db_write",
        "cds_source",
        "cds_association",
        "exposes",
        "behavior_for",
        "behavior_implementation",
        "protects",
        "metadata",
    ] {
        assert!(edges.contains(e), "no {e} edge in {edges:?}");
    }
}

#[test]
fn a_typed_instance_call_resolves_to_its_class() {
    let m = demo_model();
    let r = references(&m)
        .iter()
        .find(|r| r["edge"] == "calls_instance" && r["to"]["member"] == "ASSIST")
        .unwrap();
    assert_eq!(r["to"]["name"], "ZCL_MDL_HELPER");
    assert_eq!(r["to"]["resolved"], "project");
    assert_eq!(
        r["from"]["procedure"],
        "ZCL_MDL_SERVICE=>IF_OO_ADT_CLASSRUN~MAIN"
    );
    // through an interface reference: the interface method
    let r = references(&m)
        .iter()
        .find(|r| r["edge"] == "calls_instance" && r["to"]["member"] == "READ")
        .unwrap();
    assert_eq!(r["to"]["name"], "ZIF_MDL_API");
    assert_eq!(r["to"]["kind"], "interface");
}

#[test]
fn unresolved_names_are_external_and_runtime_names_dynamic() {
    let m = demo_model();
    let r = find_ref(&m, "cds_association", "I_CURRENCY");
    assert_eq!(r["to"]["resolved"], "external");
    let r = find_ref(&m, "submit", "ZMDL_OTHER");
    assert_eq!(r["to"]["resolved"], "external");
    let r = references(&m)
        .iter()
        .find(|r| r["edge"] == "calls_function" && r["dynamic"] == true)
        .unwrap();
    assert_eq!(r["to"]["resolved"], "dynamic");
    assert_eq!(r["to"]["name"], "LV_FM");
}

#[test]
fn database_and_rfc_edges_carry_their_details() {
    let m = demo_model();
    let read = references(&m)
        .iter()
        .find(|r| r["edge"] == "db_read" && r["to"]["name"] == "ZTMDL_TRAVEL")
        .unwrap();
    assert_eq!(read["in_loop"], true);
    assert_eq!(read["where"], true);
    assert_eq!(read["star"], false);
    assert_eq!(read["for_all_entries"], false);
    let star = references(&m)
        .iter()
        .find(|r| r["edge"] == "db_read" && r["dynamic"] == true)
        .unwrap();
    assert_eq!(star["star"], true);
    let write = find_ref(&m, "db_write", "ZTMDL_TRAVEL");
    assert_eq!(write["to"]["kind"], "table");
    assert_eq!(write["to"]["resolved"], "project");
    let rfc = find_ref(&m, "rfc", "Z_MDL_RFC");
    assert_eq!(rfc["destination"], "dynamic");
    assert_eq!(rfc["destination_dynamic"], true);
    assert_eq!(rfc["destination_operand"], "LV_DEST");
    assert_eq!(rfc["to"]["object"]["name"], "ZMDL_FG");
}

#[test]
fn references_survive_missing_dependencies() {
    let config = Config::default_for(".");
    let src = "CLASS zcl_a DEFINITION PUBLIC INHERITING FROM cl_missing.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.\nCLASS zcl_a IMPLEMENTATION.\n  METHOD run.\n    DATA lo TYPE REF TO cl_gone.\n    lo->go( ).\n    cl_gone=>make( )->more( ).\n  ENDMETHOD.\nENDCLASS.\n";
    let m: Model = model::model(
        &config,
        vec![Input::new("zcl_a.clas.abap", src)],
        &ModelOptions::default(),
    );
    let names: Vec<(&str, &str, Option<&str>)> = m
        .references
        .iter()
        .map(|r| (r.edge.as_str(), r.to.name.as_str(), r.to.member.as_deref()))
        .collect();
    assert!(names.contains(&("inherits", "CL_MISSING", None)));
    assert!(names.contains(&("calls_instance", "CL_GONE", Some("GO"))));
    assert!(names.contains(&("calls_static", "CL_GONE", Some("MAKE"))));
    assert!(m.references.iter().all(|r| r.to.resolved == "external"));
}

#[test]
fn data_definitions_list_sources_annotations_and_associations() {
    let m = demo_model();
    let cds = &object(&m, "DDLS", "ZI_MDL_TRAVEL")["cds"];
    assert_eq!(cds["kind"], "view_entity");
    assert_eq!(cds["root"], true);
    assert_eq!(cds["authorization_check"], "CHECK");
    assert_eq!(cds["parameters"], serde_json::json!(["p_date"]));
    assert_eq!(cds["protected_by"], serde_json::json!(["ZI_MDL_TRAVEL"]));
    let keys: Vec<&str> = cds["annotations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"ObjectModel.usageType.dataClass"));
    let sources = cds["sources"].as_array().unwrap();
    assert_eq!(sources[0]["role"], "from");
    assert_eq!(sources[0]["alias"], "t");
    assert_eq!(sources[0]["target"]["resolved"], "project");
    assert_eq!(sources[1]["join"], "left outer");
    assert_eq!(sources[1]["target"]["resolved"], "external");
    assert_eq!(cds["associations"][0]["name"], "_Currency");
    let projection = &object(&m, "DDLS", "ZC_MDL_TRAVEL")["cds"];
    assert_eq!(projection["kind"], "projection_view");
    assert_eq!(
        projection["sources"][0]["target"]["object"]["name"],
        "ZI_MDL_TRAVEL"
    );
}

#[test]
fn access_controls_classify_their_conditions() {
    let m = demo_model();
    let grant = &object(&m, "DCLS", "ZI_MDL_TRAVEL")["dcl"]["grants"][0];
    assert_eq!(grant["authorization_check"], "CHECK");
    // the commented-out condition does not count
    assert_eq!(
        grant["conditions"],
        serde_json::json!([
            { "kind": "aspect_pfcg_auth", "authorization_objects": ["S_CARRID"] },
            { "kind": "where" }
        ])
    );
    let grant = &object(&m, "DCLS", "ZC_MDL_TRAVEL")["dcl"]["grants"][0];
    assert_eq!(grant["authorization_check"], "NOT_REQUIRED");
    assert_eq!(
        grant["conditions"],
        serde_json::json!([{ "kind": "projection", "entity": "ZI_MDL_TRAVEL" }])
    );
}

#[test]
fn grant_conditions_of_every_kind() {
    let config = Config::default_for(".");
    let src = "define role ZR {\n  grant select on ZA where true;\n  grant select on ZB;\n  grant select on ZC where ( inheriting conditions from entity ZX replacing { root with _Root } ) and F = 'X';\n  grant select on ZD where inheriting conditions from super;\n}\n";
    let m = model::model(
        &config,
        vec![Input::new("zr.dcls.asdcls", src)],
        &ModelOptions::default(),
    );
    let d = m.objects[0].dcl.as_ref().unwrap();
    let kinds: Vec<Vec<(&str, Option<&str>)>> = d
        .grants
        .iter()
        .map(|g| {
            g.conditions
                .iter()
                .map(|c| (c.kind.as_str(), c.entity.as_deref()))
                .collect()
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            vec![("literal_true", None)],
            vec![("none", None)],
            vec![("inherit", Some("ZX")), ("where", None)],
            vec![("inherit", Some("super"))],
        ]
    );
    assert!(d.grants.iter().all(|g| g.target.resolved == "external"));
}

#[test]
fn constant_projection_and_role_inheritance_conditions() {
    let config = Config::default_for(".");
    let src = "define role ZR {\n  grant select on ZA where 1 = 1;\n  grant select on ZB where 1 = 0;\n  grant select on ZC as projection on ZI_BASE;\n  grant select on ZD inherit ZR_BASE;\n  grant select on ZE inherit ZR_BASE or F = 'X';\n  grant select on ZF inherit ZR_BASE and where ( a ) = aspect pfcg_auth( S_X, F, ACTVT = '03' );\n}\n";
    let old = "define role ZR2 {\n  inherit ZR_BASE for grant select on ZG;\n}\n";
    let m = model::model(
        &config,
        vec![
            Input::new("zr.dcls.asdcls", src),
            Input::new("zr2.dcls.asdcls", old),
        ],
        &ModelOptions::default(),
    );
    type Conditions = Vec<(String, Option<String>)>;
    let kinds: Vec<(String, Conditions)> = m
        .objects
        .iter()
        .filter_map(|o| o.dcl.as_ref())
        .flat_map(|d| &d.grants)
        .map(|g| {
            (
                g.entity.clone(),
                g.conditions
                    .iter()
                    .map(|c| (c.kind.clone(), c.entity.clone().or(c.role.clone())))
                    .collect(),
            )
        })
        .collect();
    let s = |x: &str| x.to_string();
    let base = Some(s("ZR_BASE"));
    assert_eq!(
        kinds,
        vec![
            (s("ZA"), vec![(s("literal_true"), None)]),
            (s("ZB"), vec![(s("literal_false"), None)]),
            (s("ZC"), vec![(s("projection"), Some(s("ZI_BASE")))]),
            (s("ZD"), vec![(s("inherit_role"), base.clone())]),
            (
                s("ZE"),
                vec![(s("inherit_role"), base.clone()), (s("where"), None)]
            ),
            (
                s("ZF"),
                vec![
                    (s("inherit_role"), base.clone()),
                    (s("aspect_pfcg_auth"), None)
                ]
            ),
            (s("ZG"), vec![(s("inherit_role"), base)]),
        ]
    );
    let protected: Vec<&str> = m
        .references
        .iter()
        .filter(|r| r.edge == "protects")
        .map(|r| r.to.name.as_str())
        .collect();
    assert!(protected.contains(&"ZG"), "{protected:?}");
}

#[test]
fn database_writes_without_a_host_variable() {
    let config = Config::default_for(".");
    let src = "CLASS zcl_m DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\n    DATA mt TYPE STANDARD TABLE OF zlog.\nENDCLASS.\nCLASS zcl_m IMPLEMENTATION.\n  METHOD run.\n    DATA ls_log TYPE zlog.\n    DATA lt TYPE STANDARD TABLE OF zlog.\n    MODIFY zlog FROM ls_log.\n    MODIFY zlog FROM @( VALUE zlog( id = 1 ) ).\n    DELETE zlog3 FROM ls_log.\n    MODIFY lt FROM ls_log.\n    DELETE lt FROM ls_log.\n    MODIFY mt FROM ls_log.\n    DELETE lt FROM 1.\n    MODIFY lt FROM ls_log INDEX 1.\n  ENDMETHOD.\nENDCLASS.\n";
    let m = model::model(
        &config,
        vec![Input::new("zcl_m.clas.abap", src)],
        &ModelOptions::default(),
    );
    let writes: Vec<(u32, &str)> = m
        .references
        .iter()
        .filter(|r| r.edge == "db_write")
        .map(|r| (r.line, r.to.name.as_str()))
        .collect();
    assert_eq!(writes, vec![(11, "ZLOG"), (12, "ZLOG"), (13, "ZLOG3")]);
    let v = serde_json::to_value(&m).unwrap();
    let sinks: Vec<u64> = v["security_facts"]["procedures"][0]["sinks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kind"] == "db_write")
        .map(|s| s["line"].as_u64().unwrap())
        .collect();
    assert_eq!(sinks, vec![11, 12, 13]);
}

#[test]
fn static_member_access_is_a_reference() {
    let config = Config::default_for(".");
    let intf = "INTERFACE zif_cfg PUBLIC.\n  CONSTANTS c_max TYPE i VALUE 10.\n  CLASS-DATA gv_x TYPE i.\nENDINTERFACE.\n";
    let class = "CLASS zcl_u DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    CONSTANTS c_own TYPE i VALUE 1.\n    METHODS run.\nENDCLASS.\nCLASS zcl_u IMPLEMENTATION.\n  METHOD run.\n    DATA(lv) = zif_cfg=>c_max.\n    lv = zif_cfg=>c_max + zif_cfg=>gv_x + zcl_u=>c_own + cl_abap_char_utilities=>newline.\n  ENDMETHOD.\nENDCLASS.\n";
    let m = model::model(
        &config,
        vec![
            Input::new("zif_cfg.intf.abap", intf),
            Input::new("zcl_u.clas.abap", class),
        ],
        &ModelOptions::default(),
    );
    let refs: Vec<(u32, &str, Option<&str>)> = m
        .references
        .iter()
        .filter(|r| r.edge == "uses_static")
        .map(|r| (r.line, r.to.name.as_str(), r.to.member.as_deref()))
        .collect();
    assert_eq!(
        refs,
        vec![(8, "ZIF_CFG", Some("C_MAX")), (9, "ZIF_CFG", Some("GV_X"))]
    );
}

#[test]
fn every_authority_check_statement_is_listed() {
    let config = Config::default_for(".");
    let src = "REPORT zp.\nFORM f.\n  AUTHORITY-CHECK OBJECT 'Z_DEMO' ID 'ACTVT' FIELD '03'.\n  AUTHORITY-CHECK OBJECT 'Z_DEMO' ID 'ACTVT' FIELD '02' ID 'BUKRS' DUMMY.\nENDFORM.\n";
    let m = model::model(
        &config,
        vec![Input::new("zp.prog.abap", src)],
        &ModelOptions::default(),
    );
    let v = serde_json::to_value(&m.security_facts).unwrap();
    let p = &v["procedures"][0];
    assert_eq!(p["authority_checks"], serde_json::json!(["Z_DEMO"]));
    assert_eq!(
        p["authority_check_statements"],
        serde_json::json!([
            { "line": 3, "column": 3, "object": "Z_DEMO", "fields": ["ACTVT"] },
            { "line": 4, "column": 3, "object": "Z_DEMO", "fields": ["ACTVT", "BUKRS"] },
        ])
    );
}

#[test]
fn a_dynamic_rfc_destination_is_not_a_name() {
    let config = Config::default_for(".");
    let src = "REPORT zp.\nDATA iv_dest TYPE rfcdest.\nCALL FUNCTION 'ZA' DESTINATION iv_dest.\nCALL FUNCTION 'ZB' DESTINATION 'DYNAMIC'.\nCALL FUNCTION 'ZC' STARTING NEW TASK 'T' DESTINATION IN GROUP DEFAULT.\nCALL FUNCTION 'ZD' IN BACKGROUND TASK.\n";
    let m = model::model(
        &config,
        vec![Input::new("zp.prog.abap", src)],
        &ModelOptions::default(),
    );
    let rfc: Vec<(&str, &str, bool, Option<&str>)> = m
        .references
        .iter()
        .filter(|r| r.edge == "rfc")
        .map(|r| {
            (
                r.to.name.as_str(),
                r.destination.as_deref().unwrap(),
                r.destination_dynamic.unwrap(),
                r.destination_operand.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        rfc,
        vec![
            ("ZA", "dynamic", true, Some("IV_DEST")),
            ("ZB", "DYNAMIC", false, None),
            ("ZC", "dynamic", true, Some("IN GROUP DEFAULT")),
            ("ZD", "NONE", false, None),
        ]
    );
}

#[test]
fn the_abaplint_complexity_is_what_the_rule_reports() {
    let (_, inputs) = demo();
    let config = Config::from_toml(
        "extends = \"recommended\"\n[rules.cyclomatic_complexity]\nmax = 0\n",
        demo_dir(),
    )
    .unwrap();
    let report = check(&config, inputs.clone());
    let m = model::model(&config, inputs, &ModelOptions::default());
    let mut compared = 0;
    for d in report
        .diagnostics
        .iter()
        .filter(|d| d.rule == "cyclomatic_complexity")
    {
        // "Max cyclomatic complexity reached, 4, assist"
        let parts: Vec<&str> = d.message.split(", ").collect();
        let count: u32 = parts[1].parse().unwrap();
        let name = parts[2].to_ascii_uppercase();
        let file = &report.files[d.file].rel;
        let p = m
            .objects
            .iter()
            .flat_map(|o| &o.procedures)
            .find(|p| p.name == name && file.ends_with(&p.file) && p.line == d.start.line)
            .unwrap_or_else(|| panic!("no procedure {name}"));
        assert_eq!(p.metrics.cyclomatic_abaplint, count, "{name}");
        compared += 1;
    }
    assert!(compared >= 2);
}

#[test]
fn metrics_of_a_method() {
    let m = demo_model();
    let assist = &procedure(object(&m, "CLAS", "ZCL_MDL_HELPER"), "ASSIST")["metrics"];
    // LOOP, IF, ELSEIF, CATCH and the OR and AND
    assert_eq!(assist["cyclomatic"], 7);
    // LOOP 1, IF 2, ELSEIF 1, ELSE 1, CATCH 3 (nested twice), OR/AND runs 2
    assert_eq!(assist["cognitive"], 10);
    assert_eq!(assist["max_nesting"], 3);
    assert_eq!(assist["parameters"], 0);
    let run = &procedure(object(&m, "CLAS", "ZCL_MDL_SERVICE"), "RUN")["metrics"];
    assert_eq!(run["parameters"], 1);
    assert_eq!(run["lines"], 11);
}

#[test]
fn reachability_follows_calls_interfaces_and_tests() {
    let m = demo_model();
    let helper = object(&m, "CLAS", "ZCL_MDL_HELPER");
    assert_eq!(procedure(helper, "ASSIST")["reachability"], "reachable");
    assert_eq!(
        procedure(helper, "ONLY_FOR_TESTS")["reachability"],
        "test_only"
    );
    assert_eq!(
        procedure(helper, "NEVER_CALLED")["reachability"],
        "unreachable"
    );
    // only called through the interface
    let service = object(&m, "CLAS", "ZCL_MDL_SERVICE");
    assert_eq!(
        procedure(service, "ZIF_MDL_API~READ")["reachability"],
        "reachable"
    );
    assert_eq!(
        procedure(service, "IF_OO_ADT_CLASSRUN~MAIN")["entry_point"],
        "interface_implementation"
    );
    // a dynamic CALL FUNCTION makes the uncalled function module unknown
    let fg = object(&m, "FUGR", "ZMDL_FG");
    assert_eq!(procedure(fg, "Z_MDL_RFC")["entry_point"], "rfc");
    assert_eq!(procedure(fg, "Z_MDL_UNUSED")["reachability"], "unknown");
    // the service binding reaches the RAP stack
    for (t, n) in [
        ("SRVD", "ZUI_MDL_TRAVEL"),
        ("DDLS", "ZC_MDL_TRAVEL"),
        ("DDLS", "ZI_MDL_TRAVEL"),
        ("DCLS", "ZC_MDL_TRAVEL"),
        ("BDEF", "ZI_MDL_TRAVEL"),
        ("CLAS", "ZBP_MDL_TRAVEL"),
    ] {
        assert_eq!(object(&m, t, n)["reachability"], "reachable", "{t} {n}");
    }
}

#[test]
fn a_dynamic_method_call_makes_unreached_classes_unknown() {
    let config = Config::default_for(".");
    let report = "REPORT zr.\nPARAMETERS p TYPE string.\nCALL METHOD (p)=>run.\n";
    let class = "CLASS zcl_b DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    CLASS-METHODS run.\nENDCLASS.\nCLASS zcl_b IMPLEMENTATION.\n  METHOD run.\n  ENDMETHOD.\nENDCLASS.\n";
    let inputs = vec![
        Input::new("zr.prog.abap", report),
        Input::new("zcl_b.clas.abap", class),
    ];
    let m = model::model(&config, inputs.clone(), &ModelOptions::default());
    let b = m.objects.iter().find(|o| o.name == "ZCL_B").unwrap();
    assert_eq!(b.reachability, "unknown");
    assert_eq!(m.reachability.dynamic_references[0].kind, "class");
    // without the dynamic call it is unreachable
    let report = "REPORT zr.\nWRITE 'x'.\n";
    let m = model::model(
        &config,
        vec![
            Input::new("zr.prog.abap", report),
            Input::new("zcl_b.clas.abap", class),
        ],
        &ModelOptions::default(),
    );
    let b = m.objects.iter().find(|o| o.name == "ZCL_B").unwrap();
    assert_eq!(b.reachability, "unreachable");
    assert_eq!(m.reachability.unreachable_objects[0].name, "ZCL_B");
}

#[test]
fn security_facts_tell_guarded_from_unguarded_and_tainted_sinks() {
    let m = demo_model();
    let procs = m["security_facts"]["procedures"].as_array().unwrap();
    let run = procs
        .iter()
        .find(|p| p["procedure"] == "ZCL_MDL_SERVICE=>RUN")
        .unwrap();
    assert_eq!(run["authority_checks"], serde_json::json!(["S_CARRID"]));
    assert!(
        run["sinks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["guarded"] == true)
    );
    let read = procs
        .iter()
        .find(|p| p["procedure"] == "ZCL_MDL_SERVICE=>ZIF_MDL_API~READ")
        .unwrap();
    let dynamic = &read["sinks"][0];
    assert_eq!(dynamic["kind"], "dynamic_sql");
    assert_eq!(dynamic["tainted_by"], "parameter");
    assert_eq!(dynamic["guarded"], false);
    let entries = m["security_facts"]["entry_points"].as_array().unwrap();
    let main = entries
        .iter()
        .find(|e| e["procedure"] == "ZCL_MDL_SERVICE=>IF_OO_ADT_CLASSRUN~MAIN")
        .unwrap();
    assert_eq!(main["authority_checks"], serde_json::json!(["S_CARRID"]));
    let unguarded: Vec<(&str, u64)> = main["unguarded_sinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["kind"].as_str().unwrap(), s["line"].as_u64().unwrap()))
        .collect();
    // the helper's SELECT and the interface method's, not RUN's UPDATE
    assert!(unguarded.contains(&("db_read", 17)));
    assert!(unguarded.contains(&("dynamic_sql", 22)));
    assert!(!unguarded.iter().any(|(k, _)| *k == "db_write"));
    let report = entries.iter().find(|e| e["kind"] == "report").unwrap();
    let tainted: Vec<&str> = report["tainted_sinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["tainted_by"].as_str().unwrap())
        .collect();
    assert_eq!(tainted, ["selection_screen", "parameter"]);
}

#[test]
fn without_a_catalog_nothing_is_annotated() {
    let (config, inputs) = demo();
    let m = model::model(&config, inputs, &ModelOptions::default());
    assert!(m.catalog.is_none());
    assert!(m.references.iter().all(|r| r.to.release_state.is_none()));
    let json = render(&m);
    assert!(!json.contains("release_state"));
}

#[test]
fn the_catalog_annotates_external_names_and_lists_the_rest() {
    let m = demo_model();
    let t000 = references(&m)
        .iter()
        .find(|r| r["edge"] == "db_read" && r["to"]["name"] == "T000")
        .unwrap();
    assert_eq!(t000["to"]["release_state"], "deprecated");
    assert_eq!(t000["to"]["successor"], "I_CLIENT");
    let su01 = find_ref(&m, "call_transaction", "SU01");
    assert_eq!(su01["to"]["release_state"], "notToBeReleased");
    let unmatched = m["catalog"]["unmatched"].as_array().unwrap();
    assert!(unmatched.contains(&serde_json::json!({ "kind": "program", "name": "ZMDL_OTHER" })));
}

#[test]
fn the_catalog_reads_sap_release_lists() {
    let text = r#"{"formatVersion":"1","objectReleaseInfo":[{"tadirObject":"CLAS","tadirObjName":"CL_OLD","objectType":"CLAS","objectKey":"CL_OLD","state":"deprecated","successors":[{"tadirObject":"CLAS","tadirObjName":"CL_NEW"}]}]}"#;
    let c = Catalog::parse(text).unwrap();
    assert_eq!(c.len(), 1);
    assert!(Catalog::parse("{}").is_err());
}

#[test]
fn a_cached_run_gives_the_same_output() {
    let dir = tempfile::tempdir().unwrap();
    let (config, inputs) = demo();
    let mut options = demo_options(&config);
    let plain = render(&model::model(&config, inputs.clone(), &options));
    options.cache_dir = Some(dir.path().to_path_buf());
    let first = render(&model::model(&config, inputs.clone(), &options));
    let entries: Vec<PathBuf> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(!entries.is_empty());
    let second = render(&model::model(&config, inputs.clone(), &options));
    assert_eq!(plain, first);
    assert_eq!(first, second);
    // an entry of another version is not used
    for e in &entries {
        let text = std::fs::read_to_string(e).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        v["version"] = "0.0.0-other".into();
        v["local"]["statements"] = 999.into();
        std::fs::write(e, v.to_string()).unwrap();
    }
    let third = render(&model::model(&config, inputs, &options));
    assert_eq!(plain, third);
}

#[test]
fn changed_objects_come_with_their_dependents() {
    let (config, inputs) = demo();
    let options = ModelOptions {
        changed: Some(vec!["src/sub/zcl_mdl_helper.clas.abap".into()]),
        changed_since: Some("HEAD".into()),
        ..ModelOptions::default()
    };
    let m = model::model(&config, inputs, &options);
    let changed = m.changed.as_ref().unwrap();
    assert_eq!(changed.objects[0].name, "ZCL_MDL_HELPER");
    let dependents: Vec<&str> = changed.dependents.iter().map(|k| k.name.as_str()).collect();
    assert!(dependents.contains(&"ZCL_MDL_SERVICE"));
    let names: Vec<&str> = m.objects.iter().map(|o| o.name.as_str()).collect();
    assert!(names.contains(&"ZCL_MDL_HELPER"));
    assert!(!names.contains(&"ZMDL_REPORT"));
    assert!(m.references.iter().all(|r| r.file.contains("zcl_mdl")));
}

/// Every field of the demo model is described in
/// `docs/schema/model.schema.json` (#150). The schema itself allows unknown
/// fields, so that consumers keep working when fields are added; this test
/// keeps the schema complete. CI validates the output against the schema.
#[test]
fn the_schema_describes_every_field() {
    fn resolve<'a>(root: &'a Value, s: &'a Value) -> &'a Value {
        match s["$ref"].as_str() {
            Some(r) => resolve(root, &root["$defs"][r.trim_start_matches("#/$defs/")]),
            None => s,
        }
    }
    fn walk(root: &Value, schema: &Value, value: &Value, path: &str, missing: &mut Vec<String>) {
        let schema = resolve(root, schema);
        if let Some(any) = schema["oneOf"].as_array() {
            let fits = any.iter().find(|s| {
                let s = resolve(root, s);
                s["type"] != "null" || value.is_null()
            });
            if let (Some(s), false) = (fits, value.is_null()) {
                walk(root, s, value, path, missing);
            }
            return;
        }
        match value {
            Value::Object(map) => {
                for (key, v) in map {
                    let p = format!("{path}.{key}");
                    match schema["properties"].get(key) {
                        Some(s) => walk(root, s, v, &p, missing),
                        None => missing.push(p),
                    }
                }
            }
            Value::Array(items) => {
                for v in items {
                    walk(root, &schema["items"], v, &format!("{path}[]"), missing);
                }
            }
            _ => {}
        }
    }
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema/model.schema.json"),
    )
    .unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    let mut missing = Vec::new();
    walk(&schema, &schema, &demo_model(), "$", &mut missing);
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "not in the schema: {missing:?}");
}
