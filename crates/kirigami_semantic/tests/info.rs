use abap_syntax::SourceText;
use kirigami_parser::abap;
use kirigami_semantic::abapgit::classify;
use kirigami_semantic::{FileInfo, RegistryBuilder};

fn info(src: &str) -> FileInfo {
    FileInfo::of_abap(&abap::parse(&SourceText::from_normalized(src)).source_file())
}

#[test]
fn class_definition_collects_methods_interfaces_and_aliases() {
    let i = info(
        "CLASS zcl_a DEFINITION PUBLIC ABSTRACT INHERITING FROM zcl_base FOR TESTING.\n\
         PUBLIC SECTION.\n\
         INTERFACES zif_a PARTIALLY IMPLEMENTED.\n\
         INTERFACES zif_b ABSTRACT METHODS go stop.\n\
         INTERFACES zif_c ALL METHODS ABSTRACT.\n\
         ALIASES run FOR zif_a~run.\n\
         METHODS: one ABSTRACT, two REDEFINITION.\n\
         CLASS-METHODS three.\n\
         ENDCLASS.\n\
         CLASS zcl_a IMPLEMENTATION.\n\
         METHOD three.\n\
         ENDMETHOD.\n\
         ENDCLASS.\n",
    );
    let c = i.class("ZCL_A").expect("class definition");
    assert!(c.is_abstract && c.for_testing);
    assert!(
        c.superclass
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("zcl_base"))
    );
    let names: Vec<_> = c
        .methods
        .iter()
        .map(|m| m.name.name.to_lowercase())
        .collect();
    assert_eq!(names, ["one", "two", "three"]);
    assert!(c.methods[0].is_abstract && c.methods[1].redefinition);
    assert_eq!(c.interfaces.len(), 3);
    assert!(c.interfaces[0].partial);
    assert_eq!(c.interfaces[1].abstract_methods.len(), 2);
    assert!(c.interfaces[2].all_abstract);
    assert_eq!(c.aliases.len(), 1);
    let imp = i.implementation("zcl_a").expect("class implementation");
    assert_eq!(imp.methods.len(), 1);
    assert!(imp.methods[0].is("THREE"));
}

#[test]
fn interface_collects_default_ignore_and_fail() {
    let i = info(
        "INTERFACE zif_a PUBLIC.\n\
         INTERFACES zif_b.\n\
         METHODS a DEFAULT IGNORE.\n\
         METHODS b DEFAULT FAIL.\n\
         ENDINTERFACE.\n",
    );
    let f = i.interface("zif_a").expect("interface");
    assert_eq!(f.interfaces.len(), 1);
    assert!(f.methods[0].default_ignore && f.methods[1].default_fail);
}

#[test]
fn program_xml_marks_includes() {
    let xml = "<PROGDIR><NAME>ZINC</NAME><SUBC>I</SUBC></PROGDIR>";
    assert!(FileInfo::of_xml(xml).program_include);
    assert!(!FileInfo::of_xml("<PROGDIR><SUBC>1</SUBC></PROGDIR>").program_include);
}

#[test]
fn metadata_of_generated_objects() {
    let class =
        FileInfo::of_xml("<VSEOCLASS><CATEGORY>10</CATEGORY><CLSPROXY>X</CLSPROXY></VSEOCLASS>");
    assert_eq!(class.class_category.as_deref(), Some("10"));
    assert!(class.proxy);
    let tobj = FileInfo::of_xml("<TVDIR><AREA>zfg_view</AREA></TVDIR>");
    assert_eq!(tobj.maintenance_area.as_deref(), Some("ZFG_VIEW"));
    let plain = FileInfo::of_xml("<VSEOCLASS><CLSPROXY/></VSEOCLASS>");
    assert!(!plain.proxy && plain.class_category.is_none());
}

#[test]
fn registry_gives_infos_of_all_files_of_an_object() {
    let mut b = RegistryBuilder::default();
    let main = info("CLASS zcl_a DEFINITION PUBLIC.\nENDCLASS.\n");
    let imp = info("CLASS lcl IMPLEMENTATION.\nENDCLASS.\n");
    b.add_with_info(
        1,
        classify("zcl_a.clas.locals_imp.abap").unwrap(),
        false,
        imp,
    );
    b.add_with_info(0, classify("zcl_a.clas.abap").unwrap(), false, main);
    let reg = b.build();
    let obj = reg.find("CLAS", "ZCL_A").expect("object");
    let files: Vec<_> = reg.files_of(obj).map(|(f, _)| f).collect();
    assert_eq!(files, [0, 1]);
    assert!(reg.info(0).class("zcl_a").is_some());
    assert!(reg.info(1).implementation("lcl").is_some());
    assert_eq!(reg.info(7), &FileInfo::default());
}

#[test]
fn method_with_pragma_counts_as_implemented() {
    let src = "CLASS lcl IMPLEMENTATION.\n  METHOD got_lock ##NEEDED.\n  ENDMETHOD.\n  METHOD constructor ##ADT_SUPPRESS_GENERATION.\n  ENDMETHOD.\nENDCLASS.\n";
    let p = abap::parse(&SourceText::from_normalized(src));
    let i = FileInfo::of_abap(&p.source_file());
    let imp = i.implementation("lcl").expect("implementation");
    let names: Vec<_> = imp.methods.iter().map(|m| m.name.to_lowercase()).collect();
    assert_eq!(imp.methods[0].span.end - imp.methods[0].span.start, 8);
    assert_eq!(names, ["got_lock", "constructor"]);
}
