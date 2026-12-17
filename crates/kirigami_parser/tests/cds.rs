//! Tests for the CDS parser: definitions, annotations, elements,
//! expressions, statements, errors and the lossless property.

use abap_syntax::SourceText;
use kirigami_parser::cds::{self, Dialect, SyntaxKind as K};
use kirigami_parser::debug_tree;
use proptest::prelude::*;

fn parse(src: &str, d: Dialect) -> cds::Parse {
    cds::parse(&SourceText::from_normalized(src), d)
}

fn kinds(src: &str, d: Dialect) -> Vec<K> {
    parse(src, d)
        .syntax()
        .descendants()
        .map(|n| n.kind())
        .collect()
}

fn assert_clean(src: &str, d: Dialect) -> Vec<K> {
    let p = parse(src, d);
    assert!(
        p.errors().is_empty(),
        "unexpected errors for {src:?}: {:?}\n{}",
        p.errors(),
        debug_tree(&p.syntax(), false)
    );
    assert_eq!(p.syntax().to_string(), src);
    p.syntax().descendants().map(|n| n.kind()).collect()
}

fn has(k: &[K], expected: &[K]) {
    for e in expected {
        assert!(k.contains(e), "{e:?} missing in {k:?}");
    }
}

#[test]
fn view_entity_with_select_and_associations() {
    let k = assert_clean(
        "@AccessControl.authorizationCheck: #CHECK
@EndUserText.label: 'Travel'
define root view entity ZI_Travel
  with parameters p_date : abap.dats
  as select from ztravel as t
    inner join zagency as a on a.agency_id = t.agency_id
  association [0..1] to ZI_Customer as _Customer on $projection.CustomerID = _Customer.CustomerID
  composition [0..*] of ZI_Booking as _Booking
{
  key t.travel_id as TravelID,
      @Semantics.amount.currencyCode: 'CurrencyCode'
      t.total_price as TotalPrice,
      case t.status when 'A' then 'Accepted' else 'Open' end as StatusText,
      cast( t.begin_date as abap.dats ) as BeginDate,
      concat( a.name, :p_date ) as Info,
      _Customer[inner where Country = 'DE'].Name as CustomerName,
      _Customer,
      _Booking
}
where t.status <> 'X' and not t.begin_date is null
",
        Dialect::Ddls,
    );
    has(
        &k,
        &[
            K::ViewEntityDef,
            K::ParamList,
            K::SelectSource,
            K::JoinClause,
            K::AssociationDef,
            K::Cardinality,
            K::Element,
            K::Alias,
            K::CaseExpr,
            K::CastExpr,
            K::CallExpr,
            K::ParamRef,
            K::PathFilter,
            K::WhereClause,
            K::LogicalExpr,
            K::NotExpr,
            K::ComparisonExpr,
        ],
    );
}

#[test]
fn definition_kinds() {
    let cases = [
        (
            "define view entity Z as select from t { a }",
            K::ViewEntityDef,
        ),
        ("define view Z as select from t { a }", K::ViewDef),
        (
            "define custom entity Z { key a : abap.char(3); }",
            K::CustomEntityDef,
        ),
        (
            "define abstract entity Z { a : abap.int4; }",
            K::AbstractEntityDef,
        ),
        (
            "define table function Z returns { a : abap.int4; } implemented by method zcl=>m;",
            K::TableFunctionDef,
        ),
        (
            "define hierarchy Z as parent child hierarchy( source S child to parent association _M ) { key a }",
            K::HierarchyDef,
        ),
        ("extend view entity Z with { a }", K::ExtendDef),
    ];
    for (src, kind) in cases {
        let k = assert_clean(src, Dialect::Ddls);
        assert!(k.contains(&kind), "{kind:?} missing for {src}");
    }
}

#[test]
fn projection_with_redirection() {
    let k = assert_clean(
        "define root view entity ZC_Travel provider contract transactional_query
  as projection on ZI_Travel
{
  key TravelID,
      Description : localized,
      _Booking : redirected to composition child ZC_Booking,
      virtual Discount : abap.int4
}
",
        Dialect::Ddls,
    );
    has(&k, &[K::ProjectionSource, K::RedirectedTo, K::TypeRef]);
}

#[test]
fn annotations_with_arrays_and_objects() {
    let k = assert_clean(
        "@Metadata.layer: #CORE
@UI: { headerInfo: { typeName: 'Travel', title: { value: 'TravelID' } } }
annotate entity ZC_Travel with
{
  @UI.lineItem: [ { position: 10, importance: #HIGH }, { type: #FOR_ACTION, dataAction: 'accept' } ]
  @UI.dataPoint: { targetValue: #(Target), minimumValue: -1 }
  TravelID;
  @UI.hidden
  Uuid;
}
",
        Dialect::Ddlx,
    );
    has(
        &k,
        &[
            K::AnnotateDef,
            K::AnnotationArray,
            K::AnnotationObject,
            K::AnnotationProperty,
        ],
    );
}

#[test]
fn behavior_definition() {
    let k = assert_clean(
        "managed implementation in class zbp_travel unique;
strict ( 2 );
with draft;

define behavior for ZI_Travel alias Travel
persistent table ztravel
lock master
authorization master ( instance )
{
  create;
  update ( features : instance );
  field ( readonly ) TravelID;
  association _Booking { create; with draft; }
  action acceptTravel result [1] $self;
  validation validateDates on save { create; field BeginDate, EndDate; }
  mapping for ztravel corresponding { TravelID = travel_id; }
}
",
        Dialect::Bdef,
    );
    has(&k, &[K::BehaviorDef, K::Alias, K::Block, K::Stmt, K::Group]);
}

#[test]
fn service_and_access_control() {
    let k = assert_clean(
        "@EndUserText.label: 'Travel'\ndefine service ZUI_Travel {\n  expose ZC_Travel as Travel;\n}\n",
        Dialect::Srvd,
    );
    has(&k, &[K::ServiceDef, K::Stmt, K::Alias]);
    let k = assert_clean(
        "@MappingRole: true
define role ZI_Travel {
  grant select on ZI_Travel
    where ( AgencyID ) = aspect pfcg_auth( ZAGENCY, AGENCY, ACTVT = '03' ) or true;
}
",
        Dialect::Dcl,
    );
    has(&k, &[K::RoleDef, K::WhereClause]);
}

#[test]
fn inherited_conditions_are_operands() {
    // issue 134: the inherited condition may be parenthesised and combined
    for cond in [
        "inheriting conditions from entity ZR_Demo_Root",
        "( inheriting conditions from entity ZR_Demo_Root )",
        "( inheriting conditions from entity ZR_Demo_Root replacing { root with _Root } )",
        "inheriting conditions from entity ZR_Demo_Root replacing { root with _Root }",
        "( inheriting conditions from entity ZR_Demo_Root ) and Status is not null",
        "inheriting conditions from super",
        "inheriting conditions from entity ZR_Demo_Root default true replacing { root with _Root, entity ZR_Demo_Root with _Parent._Root }",
        "Status = 'A' or ( inheriting conditions from entity ZR_Demo_Root replacing { root with _Root } and Owner = 'X' )",
    ] {
        let src = format!(
            "@MappingRole: true\ndefine role ZR_Demo_Item {{\n  grant select on ZR_Demo_Item\n    where {cond};\n}}\n"
        );
        let k = assert_clean(&src, Dialect::Dcl);
        has(&k, &[K::RoleDef, K::WhereClause, K::InheritExpr]);
    }
}

#[test]
fn comments_stay_in_the_tree() {
    assert_clean(
        "// header\ndefine view entity Z as select from t /* inline */ {\n  key a, -- dash comment\n  b // end\n}\n",
        Dialect::Ddls,
    );
}

#[test]
fn errors_are_reported_without_losing_text() {
    for (src, d) in [
        (
            "define view entity Z as select from t { a, b",
            Dialect::Ddls,
        ),
        (
            "define view entity Z as select from t { a b }",
            Dialect::Ddls,
        ),
        (
            "@UI.lineItem: [ { position: 10 } \ndefine view entity Z as select from t { a }",
            Dialect::Ddls,
        ),
        ("select * from t;", Dialect::Ddls),
        ("define behavior for Z { create; ) }", Dialect::Bdef),
        (
            "define view entity Z as select from t { a } where",
            Dialect::Ddls,
        ),
    ] {
        let p = parse(src, d);
        assert!(!p.errors().is_empty(), "no error for {src:?}");
        assert_eq!(p.syntax().to_string(), src);
    }
}

#[test]
fn deep_nesting_does_not_overflow() {
    let src = format!(
        "define view entity Z as select from t {{ {}a{} as x }}",
        "( ".repeat(5000),
        " )".repeat(5000)
    );
    assert_eq!(parse(&src, Dialect::Ddls).syntax().to_string(), src);
    let src = format!("@A: {}", "[ ".repeat(5000));
    assert_eq!(parse(&src, Dialect::Ddlx).syntax().to_string(), src);
    let src = format!("define behavior for Z {}", "{ ".repeat(5000));
    assert_eq!(parse(&src, Dialect::Bdef).syntax().to_string(), src);
}

#[test]
fn kinds_of_unknown_constructs_are_generic() {
    // Unusual but valid syntax is kept without errors.
    let k = kinds(
        "define view entity Z as select from t { a } union all select from u { a }",
        Dialect::Ddls,
    );
    assert!(k.contains(&K::UnionClause));
}

const DIALECTS: [Dialect; 5] = [
    Dialect::Ddls,
    Dialect::Ddlx,
    Dialect::Dcl,
    Dialect::Bdef,
    Dialect::Srvd,
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn any_text_round_trips(src in "\\PC{0,200}", d in 0usize..5) {
        let p = parse(&src, DIALECTS[d]);
        prop_assert_eq!(p.syntax().to_string(), src);
    }

    #[test]
    fn cds_like_text_round_trips(
        src in proptest::collection::vec(
            prop_oneof![
                Just("define"), Just("view"), Just("entity"), Just("Z"), Just("as"),
                Just("select"), Just("from"), Just("{"), Just("}"), Just("("), Just(")"),
                Just("["), Just("]"), Just(","), Just(";"), Just(":"), Just("."), Just("@"),
                Just("@<"), Just("UI.x"), Just("'s'"), Just("#E"), Just("1"), Just("="),
                Just("key"), Just("case"), Just("when"), Just("then"), Just("end"),
                Just("cast"), Just("where"), Just("and"), Just("association"), Just("//c\n"),
                Just("\n"), Just("$projection"), Just("behavior"), Just("for"),
            ],
            0..60,
        ),
        d in 0usize..5,
    ) {
        let src = src.join(" ");
        let p = parse(&src, DIALECTS[d]);
        prop_assert_eq!(p.syntax().to_string(), src);
    }
}

#[test]
fn keyword_documentation_cds_forms() {
    // Forms found by parsing the examples of the ABAP keyword documentation.
    assert_clean(
        "define view entity DEMO_ASPECT_USE
  as select from demo_ddic_types
  bind aspect DEMO_ASPECT ( id => $projection.IdVE )
  association [1] to demo_param as _Param on _Param.id = $projection.IdVE
{
  key id as IdVE,
  include DEMO_ASPECT.d34n,
  DEMO_CDS_ENUM_STACK.#FRI as friday,
  #ABDOCTYPE.'EXA' as doc_type,
  _Param(P_MyParameter: 'A').my_parameter as MyParameter,
  _Param
}
",
        Dialect::Ddls,
    );
}
