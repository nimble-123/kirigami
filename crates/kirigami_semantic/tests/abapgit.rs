use abap_syntax::cds::Dialect;
use kirigami_semantic::RegistryBuilder;
use kirigami_semantic::abapgit::{Language, classify};

#[test]
fn abapgit_names_give_object_and_part() {
    let n = classify("src/#dmo#cl_flight.clas.locals_imp.abap").unwrap();
    assert_eq!(n.object_type, "CLAS");
    assert_eq!(n.object_name, "/DMO/CL_FLIGHT");
    assert_eq!(n.part.as_deref(), Some("locals_imp"));
    assert_eq!(n.language, Language::Abap);

    let n = classify("ZRest.FUGR.Screen_0001.abap").unwrap();
    assert_eq!(
        (n.object_type.as_str(), n.object_name.as_str()),
        ("FUGR", "ZREST")
    );
    assert_eq!(n.language, Language::FlowLogic);

    let n = classify("zi_travel.ddls.asddls").unwrap();
    assert_eq!(n.language, Language::Cds(Dialect::Ddls));
    assert!(n.is_main());
    assert_eq!(classify("zcl_a.clas.xml").unwrap().language, Language::Xml);
}

#[test]
fn single_files_without_type_are_programs_or_cds_objects() {
    let n = classify("report.abap").unwrap();
    assert_eq!(
        (n.object_type.as_str(), n.object_name.as_str()),
        ("PROG", "REPORT")
    );
    assert_eq!(classify("zi_a.asbdef").unwrap().object_type, "BDEF");
    assert!(classify("README.md").is_none());
    assert!(classify("package.devc.xml").is_some());
    assert!(classify(".abapgit.xml").is_none());
    assert!(classify("x.json").is_none());
}

#[test]
fn files_of_an_object_are_grouped_and_projects_hide_dependencies() {
    let mut b = RegistryBuilder::default();
    b.add(0, classify("zcl_a.clas.testclasses.abap").unwrap(), false);
    b.add(1, classify("zcl_a.clas.abap").unwrap(), false);
    b.add(2, classify("zcl_a.clas.abap").unwrap(), true);
    b.add(3, classify("zif_b.intf.abap").unwrap(), true);
    let reg = b.build();
    let a = reg.find("clas", "zcl_a").unwrap();
    assert_eq!(reg.object(a).files, [1, 0]);
    assert!(!reg.object(a).dependency);
    assert_eq!(reg.object_of(2), None);
    let b = reg.find("INTF", "ZIF_B").unwrap();
    assert!(reg.object(b).dependency);
}
