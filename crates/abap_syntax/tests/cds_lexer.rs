use abap_syntax::cds::{self, Dialect, TokenKind};
use abap_syntax::{LexErrorKind, SourceText, TokenKind as _};

const ALL: [Dialect; 5] = [
    Dialect::Ddls,
    Dialect::Ddlx,
    Dialect::Dcl,
    Dialect::Bdef,
    Dialect::Srvd,
];

fn lex(src: &str, d: Dialect) -> cds::Lexed {
    cds::lex(&SourceText::from_normalized(src), d)
}

fn shape(src: &str, d: Dialect) -> Vec<String> {
    let lx = lex(src, d);
    lx.significant()
        .map(|i| lx.tokens[i].text(src).to_string())
        .collect()
}

fn comment_count(src: &str, d: Dialect) -> usize {
    lex(src, d)
        .tokens
        .iter()
        .filter(|t| t.kind.comment().is_some())
        .count()
}

#[test]
fn comment_forms_per_dialect() {
    for d in ALL {
        assert_eq!(comment_count("a // x\nb /* y */ c", d), 2, "{d:?}");
        let dashes = if d.dash_comments() { 1 } else { 0 };
        assert_eq!(comment_count("a -- x\nb", d), dashes, "{d:?}");
    }
    assert!(Dialect::Ddls.dash_comments());
    assert!(!Dialect::Bdef.dash_comments());
}

#[test]
fn identifiers_and_special_tokens() {
    assert_eq!(
        shape(
            "define view entity /DMO/I_Travel as select from /dmo/travel { key $projection.x, #TEXT }",
            Dialect::Ddls
        ),
        [
            "define",
            "view",
            "entity",
            "/DMO/I_Travel",
            "as",
            "select",
            "from",
            "/dmo/travel",
            "{",
            "key",
            "$projection",
            ".",
            "x",
            ",",
            "#TEXT",
            "}"
        ]
    );
    assert_eq!(shape("a / b", Dialect::Ddls), ["a", "/", "b"]);
    assert_eq!(shape("x @<Semantics.text: true", Dialect::Ddls)[1], "@<");
}

#[test]
fn kinds_of_literals() {
    let lx = lex("'it''s' 1.5", Dialect::Ddls);
    let kinds: Vec<_> = lx.significant().map(|i| lx.tokens[i].kind).collect();
    assert_eq!(kinds, [TokenKind::String, TokenKind::Number]);
}

#[test]
fn errors_are_reported_and_lexing_goes_on() {
    let lx = lex("a /* open", Dialect::Ddls);
    assert_eq!(
        lx.errors.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [LexErrorKind::UnterminatedComment]
    );
    assert_eq!(
        lx.tokens.last().map(|t| t.kind),
        Some(TokenKind::BlockComment)
    );

    let src = "a = 'open  \nb";
    let lx = lex(src, Dialect::Bdef);
    assert_eq!(
        lx.errors.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [LexErrorKind::UnterminatedLiteral]
    );
    assert_eq!(shape(src, Dialect::Bdef), ["a", "=", "'open", "b"]);
}

#[test]
fn the_tokens_cover_the_source() {
    let src = "@EndUserText.label: 'Travel'\ndefine root view entity ZI_T as select from ztravel\n{\n  key id, // c\n  'x' as y /* b */\n}\n";
    let lx = lex(src, Dialect::Ddls);
    let joined: String = lx.tokens.iter().map(|t| t.text(src)).collect();
    assert_eq!(joined, src);
    assert!(lx.errors.is_empty());
}
