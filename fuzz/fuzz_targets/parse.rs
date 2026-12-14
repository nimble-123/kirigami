//! Parses arbitrary input. The first byte selects the language like in
//! `lex` (0 = ABAP, 1..5 = DDLS, DDLX, DCL, BDEF, SRVD) plus 6 = dynpro flow
//! logic; the rest is the file. Checks that the tree is lossless and that
//! every error lies inside the text.

#![no_main]

use abap_syntax::{SourceText, Span};
use kirigami_parser::abap::{self, Mode};
use kirigami_parser::cds::{self, Dialect};
use kirigami_parser::SyntaxError;
use libfuzzer_sys::fuzz_target;

fn check(text: &str, tree: String, errors: &[SyntaxError]) {
    assert_eq!(tree, text);
    for e in errors {
        let Span { start, end } = e.span;
        assert!(start <= end);
        assert!(end as usize <= text.len());
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&lang, rest)) = data.split_first() else {
        return;
    };
    let Ok(src) = SourceText::decode(rest) else {
        return;
    };
    let dialect = match lang % 7 {
        0 => {
            let p = abap::parse_with(&src, Mode::Program);
            return check(src.text(), p.syntax().to_string(), p.errors());
        }
        6 => {
            let p = abap::parse_with(&src, Mode::FlowLogic);
            return check(src.text(), p.syntax().to_string(), p.errors());
        }
        1 => Dialect::Ddls,
        2 => Dialect::Ddlx,
        3 => Dialect::Dcl,
        4 => Dialect::Bdef,
        _ => Dialect::Srvd,
    };
    let p = cds::parse(&src, dialect);
    check(src.text(), p.syntax().to_string(), p.errors());
});
