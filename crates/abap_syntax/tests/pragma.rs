use abap_syntax::pragma::{Pragma, pseudo_comment_codes};

#[test]
fn pragma_name_and_parameters() {
    let p = Pragma::parse("##SHADOW[TEXT][]").expect("pragma");
    assert_eq!(p.name, "SHADOW");
    assert!(p.is("shadow"));
    assert_eq!(p.params().collect::<Vec<_>>(), ["TEXT", ""]);
    let p = Pragma::parse("##NEEDED").expect("pragma");
    assert_eq!(p.params().count(), 0);
    assert!(Pragma::parse("#NEEDED").is_none());
}

#[test]
fn pseudo_comments() {
    assert_eq!(
        pseudo_comment_codes("\"#EC NOTEXT \"#EC NEEDED because").collect::<Vec<_>>(),
        ["NOTEXT", "NEEDED"]
    );
    assert_eq!(pseudo_comment_codes("\"#EC CI_NOWHERE").count(), 1);
    assert_eq!(pseudo_comment_codes("\" plain").count(), 0);
}
