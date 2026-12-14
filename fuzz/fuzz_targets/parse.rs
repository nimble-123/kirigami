//! Parses arbitrary input. The first byte selects the language like in
//! `lex` (0 = ABAP, 6 = dynpro flow logic; the CDS bytes 1..5 are skipped
//! until the CDS parser exists); the rest is the file. Checks that the tree
//! is lossless and that every error lies inside the text.

#![no_main]

use abap_syntax::SourceText;
use kirigami_parser::abap::{self, Mode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&lang, rest)) = data.split_first() else {
        return;
    };
    let Ok(src) = SourceText::decode(rest) else {
        return;
    };
    let mode = match lang % 7 {
        0 => Mode::Program,
        6 => Mode::FlowLogic,
        _ => return,
    };
    let parse = abap::parse_with(&src, mode);
    assert_eq!(parse.syntax().to_string(), src.text());
    for e in parse.errors() {
        assert!(e.span.start <= e.span.end);
        assert!(e.span.end as usize <= src.text().len());
    }
});
