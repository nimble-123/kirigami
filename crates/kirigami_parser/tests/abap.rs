//! Tests for the ABAP parser: tree shape, chains, blocks, errors and the
//! lossless property.

use kirigami_parser::abap::{self, Mode, SyntaxKind as K};
use kirigami_parser::debug_tree;
use proptest::prelude::*;

fn parse(src: &str) -> abap::Parse {
    abap::parse(&abap_syntax::SourceText::from_normalized(src))
}

fn tree(src: &str) -> String {
    let parse = parse(src);
    let mut out = debug_tree(&parse.syntax(), false);
    for e in parse.errors() {
        out.push_str(&format!(
            "error {}..{}: {}\n",
            e.span.start, e.span.end, e.message
        ));
    }
    out
}

fn kinds(src: &str) -> Vec<K> {
    parse(src)
        .syntax()
        .descendants()
        .map(|n| n.kind())
        .collect()
}

fn assert_clean(src: &str) {
    let parse = parse(src);
    assert!(
        parse.errors().is_empty(),
        "unexpected errors for {src:?}: {:?}\n{}",
        parse.errors(),
        debug_tree(&parse.syntax(), false)
    );
    assert_eq!(parse.syntax().to_string(), src);
}

#[test]
fn simple_statements() {
    assert_eq!(
        tree("REPORT z.\nx = a + 1.\n"),
        "\
SourceFile
  ReportStmt
    Keyword \"REPORT\"
    Ident \"z\"
    Period \".\"
  AssignmentStmt
    PathExpr
      Ident \"x\"
    Operator \"=\"
    BinaryExpr
      PathExpr
        Ident \"a\"
      Operator \"+\"
      Literal
        Number \"1\"
    Period \".\"
"
    );
}

#[test]
fn chain_keeps_head_and_parts() {
    assert_eq!(
        tree("DATA: a TYPE i,\n      b TYPE string.\n"),
        "\
SourceFile
  ChainStmt
    ChainHead
      Keyword \"DATA\"
    Colon \":\"
    DataStmt
      Declaration
        Ident \"a\"
        Keyword \"TYPE\"
        TypeSpec
          TypeName
            Ident \"i\"
    Comma \",\"
    DataStmt
      Declaration
        Ident \"b\"
        Keyword \"TYPE\"
        TypeSpec
          TypeName
            Ident \"string\"
    Period \".\"
"
    );
}

#[test]
fn blocks_nest_with_bodies_and_clauses() {
    let src = "IF a = 1.\n  x = 1.\nELSEIF a = 2.\n  x = 2.\nELSE.\n  LOOP AT t INTO DATA(l).\n  ENDLOOP.\nENDIF.\n";
    assert_clean(src);
    let k = kinds(src);
    for expected in [
        K::IfBlock,
        K::ElseIfClause,
        K::ElseClause,
        K::LoopBlock,
        K::EndIfStmt,
        K::InlineDecl,
    ] {
        assert!(k.contains(&expected), "{expected:?} missing in {k:?}");
    }
}

#[test]
fn class_and_methods() {
    assert_clean(
        "CLASS zcl_a DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    INTERFACES zif_a.
    METHODS run IMPORTING iv_x TYPE i RETURNING VALUE(rv_y) TYPE string
      RAISING cx_static_check.
  PRIVATE SECTION.
    DATA mt_items TYPE STANDARD TABLE OF string WITH EMPTY KEY.
ENDCLASS.

CLASS zcl_a IMPLEMENTATION.
  METHOD run.
    rv_y = |{ iv_x }-{ lines( mt_items ) }|.
    TRY.
        DATA(o) = NEW zcl_b( iv_x = 1 ).
        o->go( EXPORTING a = 1 IMPORTING b = DATA(b) ).
      CATCH cx_root INTO DATA(e).
        RAISE EXCEPTION NEW cx_other( previous = e ).
    ENDTRY.
  ENDMETHOD.
ENDCLASS.
",
    );
}

#[test]
fn open_sql_and_eml() {
    assert_clean(
        "SELECT carrid, connid FROM spfli AS s
  INNER JOIN sflight AS f ON f~carrid = s~carrid
  WHERE s~carrid = @lv_carrid AND f~price > 100
  ORDER BY carrid
  INTO TABLE @DATA(lt_result)
  UP TO 10 ROWS.
READ ENTITIES OF zi_travel IN LOCAL MODE
  ENTITY Travel FIELDS ( status ) WITH CORRESPONDING #( keys )
  RESULT DATA(travels).
",
    );
}

#[test]
fn constructor_with_parenthesized_arithmetic() {
    assert_clean("DATA(m) = CONV decfloat34( ( ( t2 - t1 ) MOD 86400 ) / 60 ).\n");
    assert_clean("DATA(t) = VALUE ty_tab( ( a = 1 ) ( a = 2 ) ).\n");
}

#[test]
fn comments_and_pragmas_stay_in_the_tree() {
    let src = "* header\nDATA a TYPE i. \" trailing\nDATA b TYPE i ##NEEDED.\n";
    assert_clean(src);
    let parse = parse(src);
    let data = parse
        .syntax()
        .children()
        .find(|n| n.kind() == K::DataStmt)
        .expect("DATA statement");
    // The end-of-line comment belongs to the statement it follows.
    assert!(data.text().to_string().ends_with("\" trailing"));
}

#[test]
fn missing_end_and_period_are_reported() {
    assert_eq!(
        tree("IF a = 1.\n  x = 1\n"),
        "\
SourceFile
  IfBlock
    IfStmt
      Keyword \"IF\"
      ComparisonExpr
        PathExpr
          Ident \"a\"
        Operator \"=\"
        Literal
          Number \"1\"
      Period \".\"
    Body
      AssignmentStmt
        PathExpr
          Ident \"x\"
        Operator \"=\"
        Literal
          Number \"1\"
error 0..9: missing ENDIF
error 17..17: statement is not closed with a period
"
    );
}

#[test]
fn stray_end_is_reported() {
    let parse = parse("ENDLOOP.\n");
    assert_eq!(parse.errors().len(), 1);
    assert_eq!(parse.syntax().to_string(), "ENDLOOP.\n");
}

#[test]
fn unknown_statement_is_kept() {
    let src = "FOO BAR baz.\nx = 1.\n";
    let parse = parse(src);
    assert_eq!(parse.syntax().to_string(), src);
    assert!(kinds(src).contains(&K::AssignmentStmt));
}

#[test]
fn macros_are_called() {
    assert_clean("DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\nm 'x'.\n");
    assert!(
        kinds("DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\nm 'x'.\n").contains(&K::MacroCallStmt)
    );
}

#[test]
fn flow_logic_mode() {
    let src = "PROCESS BEFORE OUTPUT.\n  MODULE status_0100.\nPROCESS AFTER INPUT.\n  CHAIN.\n    FIELD a MODULE check ON CHAIN-REQUEST.\n  ENDCHAIN.\n";
    let parse = abap::parse_with(
        &abap_syntax::SourceText::from_normalized(src),
        Mode::FlowLogic,
    );
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    assert_eq!(parse.syntax().to_string(), src);
}

#[test]
fn deep_nesting_does_not_overflow() {
    let mut src = String::from("x = ");
    src.push_str(&"( ".repeat(5000));
    src.push('1');
    src.push_str(&" )".repeat(5000));
    src.push_str(".\n");
    let parse = parse(&src);
    assert_eq!(parse.syntax().to_string(), src);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn any_text_round_trips(src in "\\PC{0,200}") {
        let parse = parse(&src);
        prop_assert_eq!(parse.syntax().to_string(), src);
    }

    #[test]
    fn abap_like_text_round_trips(
        src in proptest::collection::vec(
            prop_oneof![
                Just("DATA"), Just("IF"), Just("ENDIF"), Just("."), Just(":"), Just(","),
                Just("("), Just(")"), Just("x"), Just("="), Just("'a'"), Just("|t{ x }|"),
                Just("\" c\n"), Just("*c\n"), Just("\n"), Just(" "), Just("->"), Just("-"),
                Just("@"), Just("SELECT"), Just("FROM"), Just("METHOD"), Just("ENDMETHOD"),
                Just("##P"), Just("VALUE"), Just("#"), Just("["), Just("]"),
            ],
            0..60,
        )
    ) {
        let src = src.join(" ");
        let parse = parse(&src);
        prop_assert_eq!(parse.syntax().to_string(), src);
    }
}

#[test]
fn a_keyword_with_a_glued_parenthesis_is_a_method_call() {
    for src in ["refresh( iv_action ).\n", "add( 1 ).\n", "clear( ).\n"] {
        assert_clean(src);
        let k = kinds(src);
        assert!(
            !k.contains(&K::RefreshStmt) && !k.contains(&K::AddStmt) && !k.contains(&K::ClearStmt),
            "{src}: {k:?}"
        );
    }
    assert!(kinds("REFRESH itab.\n").contains(&K::RefreshStmt));
}

#[test]
fn a_pragma_behind_a_name_is_outside_the_name() {
    let t = tree("CLASS lcl IMPLEMENTATION.\n  METHOD run ##NEEDED.\n  ENDMETHOD.\nENDCLASS.\n");
    assert!(
        t.contains("          Name\n            Ident \"run\"\n          Pragma \"##NEEDED\""),
        "{t}"
    );
}

#[test]
fn obsolete_forms_and_occurences() {
    assert_clean("FORM f DEFINITION USING p.\n");
    assert!(kinds("FORM f DEFINITION.\n").contains(&K::FormDefinitionStmt));
    assert_clean("FORM f IMPLEMENTATION.\nENDFORM.\n");
    assert_clean("REPLACE ALL OCCURENCES OF 'a' IN s WITH 'b'.\n");
    assert_clean("FIND FIRST OCCURENCE OF 'a' IN s.\n");
    assert_clean("CALL TRANSFORMATION id SOURCE x = y RESULT XML r OBJECTS o = p.\n");
}

#[test]
fn commit_entities_variants() {
    // Every form from the ABAP keyword documentation (COMMIT ENTITIES).
    assert_clean(
        "\
COMMIT ENTITIES.
COMMIT ENTITIES IN SIMULATION MODE.
COMMIT ENTITIES RESPONSES FAILED FINAL(failed_late) REPORTED FINAL(reported_late).
COMMIT ENTITIES RESPONSES REPORTED FINAL(rep).
COMMIT ENTITIES IN SIMULATION MODE RESPONSE OF demo_cds_update REPORTED ls_report.
COMMIT ENTITIES
  RESPONSE OF demo_managed_root_2 FAILED FINAL(failed1a) REPORTED FINAL(reported1a)
  RESPONSE OF demo_managed_assoc_custom FAILED FINAL(failed2a) REPORTED FINAL(reported2a).
COMMIT ENTITIES RESPONSES OF dyn_tab FAILED FINAL(failed1) REPORTED FINAL(reported1).
COMMIT ENTITIES RESPONSES OF dyn_tab.
COMMIT ENTITIES IN SIMULATION MODE
             RESPONSES OF lt_roots
             FAILED DATA(lt_failed_sim)
             REPORTED DATA(lt_reported_sim).
COMMIT ENTITIES FAILED DATA(f) REPORTED DATA(r).
COMMIT ENTITIES BEGIN.
COMMIT ENTITIES BEGIN IN SIMULATION MODE.
COMMIT ENTITIES BEGIN RESPONSES FAILED FINAL(failed_late) REPORTED FINAL(reported_late).
COMMIT ENTITIES BEGIN RESPONSE OF demo_rap_luw_ln_u FAILED DATA(f).
COMMIT ENTITIES BEGIN IN SIMULATION MODE RESPONSES OF dyn_tab FAILED DATA(f).
CONVERT KEY OF demo_rap_luw_ln_u FROM TEMPORARY ls_pre TO DATA(ls_final).
CONVERT KEY OF demo_rap_luw_ln_u FROM ls_pre TO ls_final.
COMMIT ENTITIES END.
",
    );
}
