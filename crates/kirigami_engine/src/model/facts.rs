//! The facts of one file: those that depend only on the file (cached by
//! content) and those that need the registry.

use super::metrics::{self, Procedure};
use super::statements::{self, LineClass, Pos, StatementFact};
use super::{Lines, cds, refs, security};
use crate::config::Config;
use crate::run::{Parsed, Tree};
use abap_syntax::{LineIndex, Span};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_parser::{cds as cds_parser, span_of};
use kirigami_semantic::{Language, Registry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) struct FileFacts {
    pub id: usize,
    pub rel: String,
    pub local: Local,
    pub global: Global,
}

/// What follows from the file alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Local {
    pub lines: Lines,
    pub statements: u32,
    pub unknown_statements: u32,
    pub parse_errors: u32,
    pub procedures: Vec<Procedure>,
    pub stream: Option<Vec<StatementFact>>,
    /// The description of a package (`CTEXT` of `package.devc.xml`).
    pub description: Option<String>,
}

/// What needs the other files.
#[derive(Debug, Default)]
pub(crate) struct Global {
    /// By procedure ID.
    pub parameters: BTreeMap<String, u32>,
    /// Procedures that are entry points, by ID, with the reason.
    pub entry_procedures: BTreeMap<String, String>,
    pub entry_point: Option<String>,
    pub cds: Option<cds::CdsFacts>,
    pub dcl: Option<cds::DclFacts>,
    pub references: Vec<refs::Reference>,
    pub security: Vec<security::ProcedureSecurity>,
}

fn abap_class(kind: K) -> LineClass {
    if kind.is_comment() {
        LineClass::Comment
    } else if kind.is_trivia() {
        LineClass::Space
    } else {
        LineClass::Code
    }
}

fn cds_class(kind: cds_parser::SyntaxKind) -> LineClass {
    if kind.is_comment() {
        LineClass::Comment
    } else if kind.is_trivia() {
        LineClass::Space
    } else {
        LineClass::Code
    }
}

/// Maps spans of the analysed (macro-expanded) text to the source.
pub(crate) fn mapper(p: &Parsed) -> impl Fn(Span) -> Span + '_ {
    move |s: Span| match &p.expanded {
        Some(e) => e.expansion.map_span(s).0,
        None => s,
    }
}

pub(crate) fn pos(lines: &LineIndex<'_>, offset: u32) -> Pos {
    let p = lines.position(offset);
    Pos {
        line: p.line,
        column: p.column,
    }
}

pub(crate) fn local(p: &Parsed, with_stream: bool) -> Local {
    let text = p.text.text();
    let lines = LineIndex::new(text);
    match &p.tree {
        Tree::Abap(parse) if p.error.is_none() => {
            let root = parse.syntax();
            let line_count = statements::count_lines(
                text,
                root.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .map(|t| (span_of(t.text_range()), abap_class(t.kind()))),
            );
            let counted: Vec<SyntaxNode> = statements::counted(&root).collect();
            let unknown = counted
                .iter()
                .filter(|n| n.kind() == K::UnknownStmt)
                .count();
            let (checked_text, checked) = p.checked();
            let checked_root = checked.map_or_else(|| root.clone(), |c| c.syntax());
            let _ = checked_text;
            let map = mapper(p);
            let procedures = if crate::run::is_abap_object(p.name.as_ref()) {
                metrics::procedures(&checked_root, &lines, &map)
            } else {
                Vec::new()
            };
            let stream = with_stream.then(|| stream(p, &counted, &lines));
            Local {
                lines: line_count,
                statements: counted.len() as u32,
                unknown_statements: unknown as u32,
                parse_errors: parse.errors().len() as u32,
                procedures,
                stream,
                description: None,
            }
        }
        Tree::Cds(parse, _) if p.error.is_none() => Local {
            lines: statements::count_lines(
                text,
                parse
                    .syntax()
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .map(|t| (span_of(t.text_range()), cds_class(t.kind()))),
            ),
            parse_errors: parse.errors().len() as u32,
            ..Local::default()
        },
        _ if p.error.is_some()
            && p.name
                .as_ref()
                .is_some_and(|n| n.language != Language::Xml && n.language != Language::Json) =>
        {
            Local {
                parse_errors: 1,
                ..Local::default()
            }
        }
        Tree::Xml if p.name.as_ref().is_some_and(|n| n.object_type == "DEVC") => Local {
            description: kirigami_semantic::xml::element(text, "CTEXT")
                .map(|t| kirigami_semantic::xml::unescape(t.trim())),
            ..Local::default()
        },
        _ => Local::default(),
    }
}

fn stream(p: &Parsed, counted: &[SyntaxNode], lines: &LineIndex<'_>) -> Vec<StatementFact> {
    // the kinds of the statements each macro call expands to
    let mut expansions: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    if let Some(e) = &p.expanded {
        for n in statements::counted(&e.parse.syntax()) {
            let span = span_of(kirigami_parser::abap::ast::trimmed_range(&n));
            if let kirigami_parser::abap::macros::Origin::Macro(call) =
                e.expansion.origin(span.start)
            {
                expansions
                    .entry(call.start)
                    .or_default()
                    .push(statements::kind_name(&n));
            }
        }
    }
    counted
        .iter()
        .map(|n| {
            let span = span_of(kirigami_parser::abap::ast::trimmed_range(n));
            let block_parent = n
                .ancestors()
                .skip(1)
                .find(|a| a.kind().is_block())
                .and_then(|b| b.children().find(|c| c.kind().is_statement()))
                .filter(|opener| opener != n)
                .map(|opener| statements::kind_name(&opener));
            let expansion = (n.kind() == K::MacroCallStmt)
                .then(|| {
                    expansions
                        .iter()
                        .find(|(start, _)| {
                            span.start <= **start && **start < span.end.max(span.start + 1)
                        })
                        .map(|(_, kinds)| kinds.clone())
                })
                .flatten();
            StatementFact {
                kind: statements::kind_name(n),
                start: pos(lines, span.start),
                end: pos(lines, span.end),
                text: statements::statement_text(n),
                block_parent,
                expansion,
            }
        })
        .collect()
}

pub(crate) fn global(
    config: &Config,
    registry: &Registry,
    index: &refs::Index,
    id: usize,
    p: &Parsed,
) -> Global {
    let mut g = Global::default();
    if p.error.is_some() {
        return g;
    }
    let Some(name) = p.name.as_ref() else {
        return g;
    };
    let lines = LineIndex::new(p.text.text());
    match &p.tree {
        Tree::Abap(_) if crate::run::is_abap_object(Some(name)) => {
            let (_, Some(parse)) = p.checked() else {
                return g;
            };
            let root = parse.syntax();
            let map = mapper(p);
            g.parameters = parameters(registry, id, &root);
            let (found, db_writes) = refs::abap(config, registry, index, id, &root, &lines, &map);
            g.security = security::procedures(registry, id, &root, &db_writes, &lines, &map);
            g.references = found;
        }
        Tree::Cds(parse, d) => match d {
            abap_syntax::cds::Dialect::Ddls => {
                if let Some((facts, references)) =
                    cds::ddls(registry, id, &parse.source_file(), &lines)
                {
                    g.cds = Some(facts);
                    g.references = references;
                }
            }
            abap_syntax::cds::Dialect::Dcl => {
                if let Some((facts, references)) =
                    cds::dcl(registry, id, &parse.source_file(), &lines)
                {
                    g.dcl = Some(facts);
                    g.references = references;
                }
            }
            abap_syntax::cds::Dialect::Srvd => {
                g.references = cds::srvd(registry, id, &parse.source_file(), &lines);
            }
            abap_syntax::cds::Dialect::Bdef => {
                g.references = cds::bdef(registry, id, &parse.source_file(), &lines);
            }
            abap_syntax::cds::Dialect::Ddlx => {}
        },
        Tree::Xml if name.language == Language::Xml => {
            g.references = refs::metadata(registry, index, id, p.text.text(), &lines);
        }
        _ => {}
    }
    let (entry, procs) = super::reach::entry_points(registry, id, p);
    g.entry_point = entry;
    g.entry_procedures = procs;
    g
}

/// The parameter counts of the file's procedures, where the definition is
/// known.
fn parameters(registry: &Registry, id: usize, root: &SyntaxNode) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let closure = kirigami_semantic::symbols::closure(registry, id);
    let object = registry.object_of(id);
    for block in root.descendants() {
        let Some((kind, class, name)) = metrics::identify(&block) else {
            continue;
        };
        let count = match kind {
            "method" => {
                let class = class.clone().unwrap_or_default();
                method_parameters(registry, &closure, &class, &name)
            }
            "form" => block
                .children()
                .find(|n| n.kind() == K::FormStmt)
                .map(|s| s.descendants().filter(|n| n.kind() == K::Parameter).count() as u32),
            _ => object.and_then(|o| {
                registry.files_of(o).find_map(|(_, info)| {
                    info.function_modules
                        .iter()
                        .find(|f| f.name.eq_ignore_ascii_case(&name))
                        .map(|f| f.parameters.len() as u32)
                })
            }),
        };
        if let Some(c) = count {
            out.insert(metrics::procedure_id(kind, class.as_deref(), &name), c);
        }
    }
    out
}

fn method_parameters(
    registry: &Registry,
    closure: &[usize],
    class: &str,
    name: &str,
) -> Option<u32> {
    let (owner, method) = match name.split_once('~') {
        Some((i, m)) => (i.to_string(), m.to_string()),
        None => (class.to_string(), name.to_string()),
    };
    let in_file = |f: usize| {
        let info = registry.info(f);
        info.classes
            .iter()
            .filter(|c| c.name.is(&owner))
            .flat_map(|c| c.methods.iter())
            .chain(
                info.interfaces
                    .iter()
                    .filter(|i| i.name.is(&owner))
                    .flat_map(|i| i.methods.iter()),
            )
            .find(|m| m.name.is(&method))
            .map(|m| m.parameters.len() as u32)
    };
    closure.iter().find_map(|f| in_file(*f)).or_else(|| {
        ["CLAS", "INTF"].iter().find_map(|t| {
            let o = registry.find(t, &owner)?;
            registry.object(o).files.iter().find_map(|f| in_file(*f))
        })
    })
}
