//! Lexes arbitrary input. The first byte selects the language (0 = ABAP,
//! 1..5 = DDLS, DDLX, DCL, BDEF, SRVD); the rest is the file. Checks that the
//! tokens cover the decoded text without gaps, overlaps or empty tokens.

#![no_main]

use abap_syntax::cds::Dialect;
use abap_syntax::{Lexed, SourceText, TokenKind, abap, cds};
use libfuzzer_sys::fuzz_target;

fn check<K: TokenKind>(text: &str, lexed: &Lexed<K>) {
    let mut at = 0u32;
    for t in &lexed.tokens {
        assert_eq!(t.span.start, at);
        assert!(t.span.end > at);
        assert!(text.is_char_boundary(t.span.end as usize));
        at = t.span.end;
    }
    assert_eq!(at as usize, text.len());
}

fuzz_target!(|data: &[u8]| {
    let Some((&lang, rest)) = data.split_first() else {
        return;
    };
    let Ok(src) = SourceText::decode(rest) else {
        return;
    };
    let dialect = match lang % 6 {
        0 => None,
        1 => Some(Dialect::Ddls),
        2 => Some(Dialect::Ddlx),
        3 => Some(Dialect::Dcl),
        4 => Some(Dialect::Bdef),
        _ => Some(Dialect::Srvd),
    };
    match dialect {
        None => check(src.text(), &abap::lex(&src)),
        Some(d) => check(src.text(), &cds::lex(&src, d)),
    }
});
