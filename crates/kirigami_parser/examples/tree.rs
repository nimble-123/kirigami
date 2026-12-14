//! Prints the syntax tree and errors of an ABAP file: `cargo run --example
//! tree -- file.abap` (or `-` for stdin).

use abap_syntax::SourceText;
use std::io::Read;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "-".into());
    let mut bytes = Vec::new();
    if path == "-" {
        let _ = std::io::stdin().read_to_end(&mut bytes);
    } else {
        bytes = std::fs::read(&path).unwrap_or_default();
    }
    let Ok(src) = SourceText::decode(&bytes) else {
        eprintln!("cannot decode {path}");
        return;
    };
    let parse = kirigami_parser::abap::parse(&src);
    print!("{}", kirigami_parser::debug_tree(&parse.syntax(), false));
    let index = abap_syntax::LineIndex::new(src.text());
    for e in parse.errors() {
        let p = index.position(e.span.start);
        println!("error {}:{}: {}", p.line, p.column, e.message);
    }
}
