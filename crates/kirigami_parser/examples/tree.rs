//! Prints the syntax tree and errors of an ABAP or CDS file: `cargo run
//! --example tree -- file` (or `-` for ABAP on stdin). The language follows
//! from the file name as in abapGit (`.asddls`, `.asddlxs`, `.asdcls`,
//! `.asbdef`, `.srvdsrv`, `.screen_NNNN.abap`, otherwise ABAP).

use abap_syntax::SourceText;
use kirigami_parser::{SyntaxError, abap, cds, debug_tree};
use std::io::Read;

fn main() -> std::io::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "-".into());
    let mut bytes = Vec::new();
    if path == "-" {
        std::io::stdin().read_to_end(&mut bytes)?;
    } else {
        bytes = std::fs::read(&path)?;
    }
    let Ok(src) = SourceText::decode(&bytes) else {
        eprintln!("cannot decode {path}");
        return Ok(());
    };
    let dialect = [
        (".asddls", cds::Dialect::Ddls),
        (".asddlxs", cds::Dialect::Ddlx),
        (".asdcls", cds::Dialect::Dcl),
        (".asbdef", cds::Dialect::Bdef),
        (".srvdsrv", cds::Dialect::Srvd),
    ]
    .into_iter()
    .find(|(ext, _)| path.ends_with(ext))
    .map(|(_, d)| d);
    let errors: Vec<SyntaxError> = match dialect {
        Some(d) => {
            let parse = cds::parse(&src, d);
            print!("{}", debug_tree(&parse.syntax(), false));
            parse.errors().to_vec()
        }
        None => {
            let mode = if path.contains(".screen_") {
                abap::Mode::FlowLogic
            } else {
                abap::Mode::Program
            };
            let parse = abap::parse_with(&src, mode);
            print!("{}", debug_tree(&parse.syntax(), false));
            parse.errors().to_vec()
        }
    };
    let index = abap_syntax::LineIndex::new(src.text());
    for e in errors {
        let p = index.position(e.span.start);
        println!("error {}:{}: {}", p.line, p.column, e.message);
    }
    Ok(())
}
