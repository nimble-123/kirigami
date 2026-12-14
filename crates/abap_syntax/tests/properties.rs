//! Properties every lexer must have for any input (NFR-02): it never panics,
//! the tokens cover the source without gaps or overlaps, every token is
//! non-empty and lies on character boundaries, and lexing is deterministic.

use abap_syntax::{Lexed, SourceText, TokenKind, abap, cds};
use proptest::prelude::*;

fn check<K: TokenKind>(src: &str, lexed: &Lexed<K>) {
    let mut at = 0u32;
    for t in &lexed.tokens {
        assert_eq!(t.span.start, at, "gap or overlap before {t:?}");
        assert!(t.span.end > t.span.start, "empty token {t:?}");
        assert!(src.is_char_boundary(t.span.end as usize));
        at = t.span.end;
    }
    assert_eq!(at as usize, src.len(), "tokens do not reach the end");
    for e in &lexed.errors {
        assert!(e.span.end as usize <= src.len());
        assert!(src.is_char_boundary(e.span.start as usize));
        assert!(src.is_char_boundary(e.span.end as usize));
    }
}

fn all(src: &str) {
    let s = SourceText::from_normalized(src);
    let a = abap::lex(&s);
    check(src, &a);
    assert_eq!(a, abap::lex(&s));
    for d in [cds::Dialect::Ddls, cds::Dialect::Bdef] {
        let c = cds::lex(&s, d);
        check(src, &c);
        assert_eq!(c, cds::lex(&s, d));
    }
}

/// Characters that matter to the lexers, plus some multi-byte ones.
fn abapish() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("'"),
            Just("`"),
            Just("|"),
            Just("{"),
            Just("}"),
            Just("\\"),
            Just("\""),
            Just("\"!"),
            Just("\"#EC "),
            Just("*"),
            Just("##"),
            Just("["),
            Just("]"),
            Just("."),
            Just(","),
            Just(":"),
            Just("("),
            Just(")"),
            Just("@"),
            Just("->"),
            Just("=>"),
            Just("~"),
            Just("-"),
            Just("/"),
            Just("/*"),
            Just("*/"),
            Just("--"),
            Just("//"),
            Just("$"),
            Just("#"),
            Just(" "),
            Just("\t"),
            Just("\r"),
            Just("\n"),
            Just("a"),
            Just("1"),
            Just("ä"),
            Just("€"),
            Just("𝄞"),
            Just("DEFINE m"),
            Just("END-OF-DEFINITION"),
            Just("EXEC SQL"),
            Just("ENDEXEC"),
            Just("METHOD m BY DATABASE PROCEDURE"),
            Just("ENDMETHOD"),
        ],
        0..64,
    )
    .prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn abap_like_input(src in abapish()) {
        all(&src);
    }

    #[test]
    fn arbitrary_input(src in "\\PC*") {
        all(&src);
    }
}
