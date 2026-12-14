//! Tests for the typed views over the ABAP and CDS trees (FR-05, NFR-03).

use abap_syntax::SourceText;
use kirigami_parser::abap::{self, SyntaxKind as K, ast::AstNode as _};
use kirigami_parser::cds::{self, Dialect, SyntaxKind as C};

fn abap(src: &str) -> abap::Parse {
    abap::parse(&SourceText::from_normalized(src))
}

const CLASS: &str = "CLASS zcl_a DEFINITION PUBLIC.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.
CLASS zcl_a IMPLEMENTATION.
  METHOD run. \" start
    DATA: a TYPE i, b TYPE i ##NEEDED.
    IF a = 1 AND NOT b IS INITIAL.
      a = 2.
    ELSE.
      CLEAR b. \"#EC CI_NOORDER
    ENDIF.
  ENDMETHOD.
ENDCLASS.
";

#[test]
fn statements_include_chain_parts() {
    let p = abap(CLASS);
    let kinds: Vec<K> = p.source_file().statements().map(|s| s.kind()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == K::DataStmt).count(), 2);
    let data: Vec<_> = p
        .source_file()
        .statements()
        .filter(|s| s.kind() == K::DataStmt)
        .collect();
    assert_eq!(data[0].keywords(), "DATA");
    assert_eq!(data[1].name().as_deref(), Some("b"));
    assert!(data[0].chain().is_some());
    assert_eq!(data[1].pragmas().len(), 1);
    assert!(data[1].period().is_some());
    assert!(data[0].period().is_none());
}

#[test]
fn blocks_names_and_bodies() {
    let p = abap(CLASS);
    let method = p
        .source_file()
        .blocks()
        .find(|b| b.kind() == K::MethodBlock)
        .expect("method block");
    assert_eq!(method.name().as_deref(), Some("run"));
    assert_eq!(
        method.opener().map(|s| s.keywords()).as_deref(),
        Some("METHOD")
    );
    assert_eq!(method.closer().map(|s| s.kind()), Some(K::EndMethodStmt));
    assert_eq!(method.opener().map(|s| s.comments().len()), Some(1));
    let body: Vec<K> = method.body_statements().iter().map(|s| s.kind()).collect();
    assert_eq!(body, [K::DataStmt, K::DataStmt, K::IfStmt]);
    let class = method.parent_block().expect("class");
    assert_eq!(class.kind(), K::ClassImplementationBlock);
    assert_eq!(class.name().as_deref(), Some("zcl_a"));

    let if_block = p
        .source_file()
        .blocks()
        .find(|b| b.kind() == K::IfBlock)
        .expect("if");
    let clauses: Vec<K> = if_block.clauses().map(|c| c.kind()).collect();
    assert_eq!(clauses, [K::ElseClause]);
    let else_body = if_block.clauses().next().map(|c| c.body_statements());
    let clear = &else_body.expect("else body")[0];
    assert_eq!(clear.pseudo_comments().len(), 1);
    assert!(clear.block().is_none());
    assert_eq!(clear.enclosing_block().map(|b| b.kind()), Some(K::IfBlock));
    let else_stmt = if_block
        .clauses()
        .next()
        .and_then(|c| c.opener())
        .expect("ELSE");
    assert_eq!(else_stmt.block().map(|b| b.kind()), Some(K::IfBlock));
    assert_eq!(
        else_stmt.enclosing_block().map(|b| b.kind()),
        Some(K::MethodBlock)
    );
}

#[test]
fn conditions() {
    let p = abap(CLASS);
    let if_stmt = p
        .source_file()
        .statements()
        .find(|s| s.kind() == K::IfStmt)
        .expect("IF");
    let conds = if_stmt.conditions();
    assert_eq!(conds.len(), 1);
    assert_eq!(conds[0].kind(), K::LogicalExpr);
    assert_eq!(conds[0].operator(), "AND");
    assert_eq!(conds[0].operands().count(), 2);
}

#[test]
fn declarations_begin_and_end() {
    let p = abap("TYPES: BEGIN OF ty, a TYPE i, END OF ty.\n");
    let decls: Vec<_> = p
        .syntax()
        .descendants()
        .filter_map(abap::ast::Declaration::cast)
        .collect();
    assert_eq!(decls.len(), 3);
    assert!(decls[0].is_begin() && decls[2].is_end());
    assert_eq!(
        decls[2].name().map(|t| t.text().to_string()).as_deref(),
        Some("ty")
    );
}

#[test]
fn cds_definition_elements_and_associations() {
    let p = cds::parse(
        &SourceText::from_normalized(
            "@EndUserText.label: 'Travel'
define root view entity ZI_Travel as select from ztravel
  association [0..1] to ZI_Agency as _Agency on $projection.AgencyID = _Agency.AgencyID
  composition [0..*] of ZI_Booking as _Booking
{
  key travel_id as TravelID,
      @Semantics.amount.currencyCode: 'Currency'
      t.agency_id,
      _Agency,
      _Booking
}
",
        ),
        Dialect::Ddls,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.source_file();
    assert_eq!(
        file.annotations().map(|a| a.name()).collect::<Vec<_>>(),
        ["EndUserText.label"]
    );
    let def = file.definitions().next().expect("definition");
    assert_eq!(def.kind(), C::ViewEntityDef);
    assert_eq!(def.name().as_deref(), Some("ZI_Travel"));
    assert!(def.is_root());
    assert_eq!(def.source().as_deref(), Some("ztravel"));
    let elements = def.elements();
    assert_eq!(elements.len(), 4);
    assert!(elements[0].is_key() && !elements[1].is_key());
    assert_eq!(elements[0].name().as_deref(), Some("TravelID"));
    assert_eq!(elements[1].name().as_deref(), Some("agency_id"));
    assert_eq!(elements[1].annotations().count(), 1);
    let assocs: Vec<_> = def.associations().collect();
    assert_eq!(assocs.len(), 2);
    assert_eq!(assocs[0].name().as_deref(), Some("_Agency"));
    assert_eq!(assocs[0].target().as_deref(), Some("ZI_Agency"));
    assert_eq!(assocs[0].cardinality().as_deref(), Some("[0..1]"));
    assert!(assocs[0].condition().is_some());
    assert!(assocs[1].is_composition());
}

#[test]
fn cds_element_types_and_statements() {
    let p = cds::parse(
        &SourceText::from_normalized(
            "define custom entity ZC { key id : abap.char( 10 ); _Item : association to ZI on _Item.id = id; }",
        ),
        Dialect::Ddls,
    );
    let def = p.source_file().definitions().next().expect("definition");
    let el = def.elements();
    assert_eq!(el[0].type_ref().as_deref(), Some("abap.char( 10 )"));
    assert_eq!(
        def.associations().next().and_then(|a| a.name()).as_deref(),
        Some("_Item")
    );

    let p = cds::parse(
        &SourceText::from_normalized(
            "managed;\ndefine behavior for ZI_Travel alias Travel {\n  create;\n  association _Booking { create; }\n}\n",
        ),
        Dialect::Bdef,
    );
    let file = p.source_file();
    assert_eq!(
        file.statements().map(|s| s.words()).collect::<Vec<_>>(),
        ["managed"]
    );
    let def = file.definitions().next().expect("behavior");
    assert_eq!(def.alias().as_deref(), Some("Travel"));
    let stmts = def.statements();
    assert_eq!(stmts[0].words(), "create");
    assert_eq!(stmts[1].statements().len(), 1);
}
