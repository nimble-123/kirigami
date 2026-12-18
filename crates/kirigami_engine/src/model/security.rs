//! Security facts (FR-36): authority checks, sinks and taint.
//!
//! For each procedure (and the code of a program outside procedures):
//! the authorization objects it checks with `AUTHORITY-CHECK`, and its
//! sinks: database access, dynamic SQL, dynamic calls, `CALL
//! TRANSACTION`, RFC, `SUBMIT`, file access (`OPEN DATASET`, `DELETE
//! DATASET`) and code generation (`GENERATE SUBROUTINE POOL`, `INSERT
//! REPORT`). A sink is `guarded` when an `AUTHORITY-CHECK` comes before it
//! in its procedure (or `CALL TRANSACTION … WITH AUTHORITY-CHECK`).
//!
//! `tainted_by` says where the runtime part of a dynamic sink comes from:
//! `parameter` (a parameter of the procedure, directly or through
//! assignments in the procedure), `selection_screen` (`PARAMETERS`,
//! `SELECT-OPTIONS`), `none` (literals and local data only) or `unknown`
//! (attributes and global data). The data flow is per procedure and not
//! field-sensitive: a structure is tainted as a whole, and an assignment
//! taints its targets when any of its operands is tainted.
//!
//! For each entry point the reference graph is followed through the
//! calls: the authorization objects checked on the way, and the sinks
//! reached without a check on the path (no check in any procedure from the
//! entry point to the sink, nor before the sink in its own procedure).
//! These are facts, not findings, and carry no severity.

use super::ObjectKey;
use super::reach::EntryPoint;
use super::refs::Reference;
use abap_syntax::{LineIndex, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::AstNode as _;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_parser::span_of;
use kirigami_semantic::Registry;
use kirigami_semantic::exprtype::place_of;
use kirigami_semantic::symbols::Context as PlaceContext;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SecurityFacts {
    pub procedures: Vec<ProcedureSecurity>,
    pub entry_points: Vec<EntrySecurity>,
}

/// The checks and sinks of one procedure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ProcedureSecurity {
    pub file: String,
    pub object: ObjectKey,
    /// `None` for the code of a program outside procedures.
    pub procedure: Option<String>,
    /// The checked authorization objects, upper case; `dynamic` for one
    /// not given as a literal.
    pub authority_checks: Vec<String>,
    /// Every `AUTHORITY-CHECK` statement of the procedure, in order.
    pub authority_check_statements: Vec<AuthorityCheck>,
    pub sinks: Vec<Sink>,
}

/// One `AUTHORITY-CHECK` statement.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct AuthorityCheck {
    pub line: u32,
    pub column: u32,
    /// The authorization object, upper case, or `dynamic`.
    pub object: String,
    /// The authorization fields after `ID` given as literals, upper case.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Sink {
    pub line: u32,
    pub column: u32,
    /// `db_read`, `db_write`, `dynamic_sql`, `dynamic_call`,
    /// `call_transaction`, `rfc`, `submit`, `file` or `code_generation`.
    pub kind: String,
    pub dynamic: bool,
    pub guarded: bool,
    /// `parameter`, `selection_screen`, `none` or `unknown`.
    pub tainted_by: String,
}

/// What an entry point reaches.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct EntrySecurity {
    pub object: ObjectKey,
    pub procedure: Option<String>,
    pub kind: String,
    /// The authorization objects checked in the reached procedures.
    pub authority_checks: Vec<String>,
    /// Reached sinks with no check on the path.
    pub unguarded_sinks: Vec<SinkRef>,
    /// Reached dynamic sinks with a tainted runtime part.
    pub tainted_sinks: Vec<SinkRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct SinkRef {
    pub file: String,
    pub line: u32,
    pub kind: String,
    pub procedure: Option<String>,
    pub tainted_by: String,
}

fn literal_text(node: &SyntaxNode) -> Option<String> {
    let t = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| matches!(t.kind(), K::CharLiteral | K::StringLiteral))?;
    let text = t.text();
    Some(text[1..text.len().saturating_sub(1).max(1)].to_ascii_uppercase())
}

fn idents(node: &SyntaxNode) -> Vec<String> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == K::Ident)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// The first identifier of each operand: the variable a path starts with.
fn roots(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    for n in node.descendants().filter(|n| n.kind() == K::PathExpr) {
        if n.parent().is_some_and(|p| p.kind() == K::PathExpr) {
            continue;
        }
        if let Some(t) = n
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == K::Ident)
        {
            out.push(t.text().to_ascii_uppercase());
        }
    }
    if node.kind() == K::Dynamic && out.is_empty() {
        out = idents(node);
    }
    out
}

fn procedure_of(node: &SyntaxNode) -> (Option<SyntaxNode>, Option<String>) {
    let block = node
        .ancestors()
        .find(|a| matches!(a.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock));
    let place = place_of(node);
    let id = place
        .procedure
        .map(|p| match (&place.context, p.split_once(' ')) {
            (_, Some(("FORM", _))) | (_, Some(("FUNCTION", _))) => p,
            (PlaceContext::Class(c), _) => format!("{c}=>{p}"),
            _ => p,
        });
    (block, id)
}

/// What a statement writes: the left side of an assignment, else what
/// [`kirigami_rules::flow::statement_targets`] finds.
fn targets(stmt: &SyntaxNode) -> Vec<SyntaxNode> {
    if stmt.kind() == K::AssignmentStmt {
        let mut out = Vec::new();
        for e in stmt.children_with_tokens() {
            match e {
                NodeOrToken::Token(t) if t.kind() == K::Operator => break,
                NodeOrToken::Node(n) if matches!(n.kind(), K::PathExpr | K::InlineDecl) => {
                    out.push(n)
                }
                _ => {}
            }
        }
        return out;
    }
    kirigami_rules::flow::statement_targets(stmt)
}

/// Where the data of a procedure comes from.
struct Flow {
    /// Tainted variable to its source.
    tainted: HashMap<String, &'static str>,
    /// Variables declared in the procedure.
    locals: HashSet<String>,
}

impl Flow {
    /// The flow of a procedure block, or with `None` of the code of `root`
    /// outside procedures.
    fn new(
        block: Option<&SyntaxNode>,
        root: &SyntaxNode,
        parameters: &[String],
        selection: &HashSet<String>,
    ) -> Flow {
        let mut tainted: HashMap<String, &'static str> = HashMap::new();
        for p in parameters {
            tainted.insert(p.clone(), "parameter");
        }
        for s in selection {
            tainted.entry(s.clone()).or_insert("selection_screen");
        }
        let mut locals = HashSet::new();
        let in_scope = |n: &SyntaxNode| {
            block.is_some()
                || !n
                    .ancestors()
                    .any(|a| matches!(a.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock))
        };
        {
            let b = block.unwrap_or(root);
            for n in b.descendants().filter(|n| in_scope(n)) {
                match n.kind() {
                    K::Declaration if n.parent().is_some_and(|p| p.kind() == K::DataStmt) => {
                        if let Some(t) = n
                            .children_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .find(|t| t.kind() == K::Ident)
                        {
                            locals.insert(t.text().to_ascii_uppercase());
                        }
                    }
                    K::InlineDecl => {
                        if let Some(i) = idents(&n).first() {
                            locals.insert(i.clone());
                        }
                    }
                    _ => {}
                }
            }
            // two passes for assignments inside loops
            for _ in 0..2 {
                for stmt in b
                    .descendants()
                    .filter(|n| n.kind().is_statement() && in_scope(n))
                {
                    let targets = targets(&stmt);
                    if targets.is_empty() {
                        continue;
                    }
                    let target_names: Vec<String> = targets
                        .iter()
                        .filter_map(|t| idents(t).first().cloned())
                        .collect();
                    let source = roots(&stmt)
                        .into_iter()
                        .filter(|r| !target_names.contains(r))
                        .find_map(|r| tainted.get(&r).copied());
                    if let Some(s) = source {
                        for t in target_names {
                            tainted.entry(t).or_insert(s);
                        }
                    }
                }
            }
        }
        Flow { tainted, locals }
    }

    fn classify(&self, parts: &[SyntaxNode]) -> &'static str {
        let mut names = Vec::new();
        for p in parts {
            if p.kind() == K::Literal || (literal_text(p).is_some() && roots(p).is_empty()) {
                continue;
            }
            names.extend(roots(p));
        }
        if let Some(s) = names.iter().find_map(|n| self.tainted.get(n)) {
            return s;
        }
        if names.iter().all(|n| self.locals.contains(n)) {
            "none"
        } else {
            "unknown"
        }
    }
}

fn keyword(node: &SyntaxNode, word: &str) -> bool {
    node.children_with_tokens().any(|e| {
        e.as_token()
            .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
    })
}

fn has_seq(node: &SyntaxNode, words: &[&str]) -> bool {
    let tokens: Vec<String> = node
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    tokens.windows(words.len()).any(|w| w == words)
}

fn dynamic_parts(node: &SyntaxNode) -> Vec<SyntaxNode> {
    node.descendants()
        .filter(|n| n.kind() == K::Dynamic)
        .collect()
}

/// The checks (offset, object), sinks and block of a procedure.
type PerProcedure = (
    Vec<(u32, String)>,
    Vec<Found>,
    Option<SyntaxNode>,
    Vec<AuthorityCheck>,
);

/// A procedure (or the code outside procedures) of an object.
type Node = (ObjectKey, Option<String>);

/// A sink found in the tree, before guarding and taint.
struct Found {
    node: SyntaxNode,
    kind: &'static str,
    /// The operands known only at runtime.
    parts: Vec<SyntaxNode>,
    guarded: bool,
}

fn sinks(root: &SyntaxNode, db_writes: &[SyntaxNode]) -> Vec<Found> {
    let mut out = Vec::new();
    for n in root.descendants() {
        let found = match n.kind() {
            K::ModifyInternalStmt | K::DeleteInternalStmt if db_writes.contains(&n) => {
                Some(("db_write", Vec::new(), false))
            }
            K::SqlSelect => {
                let mut parts = dynamic_parts(&n);
                // `WHERE (cond)` is a parenthesized expression
                let mut after_where = false;
                for e in n.children_with_tokens() {
                    match e {
                        NodeOrToken::Token(t)
                            if t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("WHERE") =>
                        {
                            after_where = true
                        }
                        NodeOrToken::Node(x) if after_where && x.kind() == K::ParenExpr => {
                            parts.push(x)
                        }
                        _ => {}
                    }
                }
                let kind = if parts.is_empty() {
                    "db_read"
                } else {
                    "dynamic_sql"
                };
                Some((kind, parts, false))
            }
            K::InsertDatabaseStmt
            | K::UpdateDatabaseStmt
            | K::ModifyDatabaseStmt
            | K::DeleteDatabaseStmt => {
                let parts = dynamic_parts(&n);
                Some((
                    if parts.is_empty() {
                        "db_write"
                    } else {
                        "dynamic_sql"
                    },
                    parts,
                    false,
                ))
            }
            K::CallTransactionStmt => {
                let name = n
                    .children()
                    .find(|c| matches!(c.kind(), K::Literal | K::PathExpr | K::Dynamic));
                let parts = name
                    .filter(|c| c.kind() != K::Literal)
                    .into_iter()
                    .collect();
                Some((
                    "call_transaction",
                    parts,
                    has_seq(&n, &["WITH", "AUTHORITY-CHECK"]),
                ))
            }
            K::CallFunctionStmt => {
                let name = n.children().find(|c| c.kind() != K::NamedArg);
                let dynamic = name.as_ref().is_some_and(|c| c.kind() != K::Literal);
                let rfc = keyword(&n, "DESTINATION")
                    || has_seq(&n, &["STARTING", "NEW", "TASK"])
                    || has_seq(&n, &["IN", "BACKGROUND", "TASK"]);
                match (dynamic, rfc) {
                    (true, _) => Some(("dynamic_call", name.into_iter().collect(), false)),
                    (false, true) => Some(("rfc", Vec::new(), false)),
                    _ => None,
                }
            }
            K::CallMethodStmt | K::CreateObjectStmt | K::PerformStmt => {
                let parts = dynamic_parts(&n);
                (!parts.is_empty()).then_some(("dynamic_call", parts, false))
            }
            K::PathExpr
                if n.children().any(|c| c.kind() == K::ArgList)
                    && n.children().any(|c| c.kind() == K::Dynamic) =>
            {
                Some((
                    "dynamic_call",
                    n.children().filter(|c| c.kind() == K::Dynamic).collect(),
                    false,
                ))
            }
            K::SubmitStmt => Some(("submit", dynamic_parts(&n), false)),
            K::OpenDatasetStmt | K::DeleteDatasetStmt => {
                Some(("file", n.children().take(1).collect(), false))
            }
            K::GenerateSubroutinePoolStmt | K::InsertReportStmt => {
                Some(("code_generation", n.children().take(1).collect(), false))
            }
            _ => None,
        };
        if let Some((kind, parts, guarded)) = found {
            out.push(Found {
                node: n,
                kind,
                parts,
                guarded,
            });
        }
    }
    out
}

/// The parameter names of the procedures of a file, by procedure ID.
fn parameter_names(
    registry: &Registry,
    id: usize,
    root: &SyntaxNode,
) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let closure = kirigami_semantic::symbols::closure(registry, id);
    for block in root.descendants() {
        let Some((kind, class, name)) = super::metrics::identify(&block) else {
            continue;
        };
        let names: Vec<String> = match kind {
            "method" => {
                let class = class.clone().unwrap_or_default();
                let (owner, method) = match name.split_once('~') {
                    Some((i, m)) => (i.to_string(), m.to_string()),
                    None => (class.clone(), name.clone()),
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
                        .map(|m| {
                            m.parameters
                                .iter()
                                .map(|p| p.name.name.trim_start_matches('!').to_ascii_uppercase())
                                .collect::<Vec<_>>()
                        })
                };
                closure
                    .iter()
                    .find_map(|f| in_file(*f))
                    .or_else(|| {
                        ["CLAS", "INTF"].iter().find_map(|t| {
                            let o = registry.find(t, &owner)?;
                            registry.object(o).files.iter().find_map(|f| in_file(*f))
                        })
                    })
                    .unwrap_or_default()
            }
            "form" => block
                .children()
                .find(|n| n.kind() == K::FormStmt)
                .map(|s| {
                    s.descendants()
                        .filter(|n| n.kind() == K::Parameter)
                        .filter_map(|p| idents(&p).first().cloned())
                        .collect()
                })
                .unwrap_or_default(),
            _ => registry
                .object_of(id)
                .and_then(|o| {
                    registry.files_of(o).find_map(|(_, info)| {
                        info.function_modules
                            .iter()
                            .find(|f| f.name.eq_ignore_ascii_case(&name))
                            .map(|f| {
                                f.parameters
                                    .iter()
                                    .map(|(n, _)| n.to_ascii_uppercase())
                                    .collect()
                            })
                    })
                })
                .unwrap_or_default(),
        };
        out.insert(
            super::metrics::procedure_id(kind, class.as_deref(), &name),
            names,
        );
    }
    out
}

/// The security facts of the procedures of an ABAP file; `db_writes` are
/// the statements on internal tables that the references found to write
/// to the database.
pub(crate) fn procedures(
    registry: &Registry,
    id: usize,
    root: &SyntaxNode,
    db_writes: &[SyntaxNode],
    lines: &LineIndex<'_>,
    map: &dyn Fn(Span) -> Span,
) -> Vec<ProcedureSecurity> {
    let Some(object) = registry
        .object_of(id)
        .map(|o| super::key_of(registry.object(o)))
    else {
        return Vec::new();
    };
    let parameters = parameter_names(registry, id, root);
    let selection: HashSet<String> = root
        .descendants()
        .filter(|n| matches!(n.kind(), K::ParametersStmt | K::SelectOptionsStmt))
        .filter_map(|n| kirigami_parser::abap::ast::Statement::cast(n).and_then(|s| s.name()))
        .map(|n| n.to_ascii_uppercase())
        .collect();
    // per procedure: checks with their offsets, and sinks
    let mut by_proc: BTreeMap<Option<String>, PerProcedure> = BTreeMap::new();
    for n in root
        .descendants()
        .filter(|n| n.kind() == K::AuthorityCheckStmt)
    {
        let (block, proc_id) = procedure_of(&n);
        let object_name = n
            .children()
            .find(|c| c.kind() == K::Literal || c.kind() == K::PathExpr)
            .and_then(|c| literal_text(&c))
            .unwrap_or_else(|| "dynamic".to_string());
        let start: u32 = n.text_range().start().into();
        let span = map(span_of(kirigami_parser::abap::ast::trimmed_range(&n)));
        let p = lines.position(span.start);
        let elements: Vec<_> = n
            .children_with_tokens()
            .filter(|e| e.as_token().is_none_or(|t| !t.kind().is_trivia()))
            .collect();
        let fields = elements
            .windows(2)
            .filter_map(|w| match (&w[0], &w[1]) {
                (NodeOrToken::Token(k), NodeOrToken::Node(v))
                    if k.kind() == K::Keyword
                        && k.text().eq_ignore_ascii_case("ID")
                        && v.kind() == K::Literal =>
                {
                    literal_text(v)
                }
                _ => None,
            })
            .collect();
        let e = by_proc
            .entry(proc_id)
            .or_insert_with(|| (Vec::new(), Vec::new(), block, Vec::new()));
        e.3.push(AuthorityCheck {
            line: p.line,
            column: p.column,
            object: object_name.clone(),
            fields,
        });
        e.0.push((start, object_name));
    }
    for f in sinks(root, db_writes) {
        let (block, proc_id) = procedure_of(&f.node);
        let e = by_proc
            .entry(proc_id)
            .or_insert_with(|| (Vec::new(), Vec::new(), block, Vec::new()));
        e.1.push(f);
    }
    let mut out = Vec::new();
    for (proc_id, (checks, found, block, authority_check_statements)) in by_proc {
        let params = proc_id
            .as_ref()
            .and_then(|p| parameters.get(p))
            .cloned()
            .unwrap_or_default();
        let flow = Flow::new(block.as_ref(), root, &params, &selection);
        let mut sinks = Vec::new();
        for f in found {
            let start: u32 = f.node.text_range().start().into();
            let guarded = f.guarded || checks.iter().any(|(at, _)| *at < start);
            let span = map(span_of(kirigami_parser::abap::ast::trimmed_range(&f.node)));
            let p = lines.position(span.start);
            let dynamic = !f.parts.is_empty();
            sinks.push(Sink {
                line: p.line,
                column: p.column,
                kind: f.kind.to_string(),
                dynamic,
                guarded,
                tainted_by: if dynamic {
                    flow.classify(&f.parts).to_string()
                } else {
                    "none".to_string()
                },
            });
        }
        sinks.sort();
        sinks.dedup();
        let mut authority_checks: Vec<String> = checks.into_iter().map(|(_, o)| o).collect();
        authority_checks.sort();
        authority_checks.dedup();
        out.push(ProcedureSecurity {
            file: String::new(),
            object: object.clone(),
            procedure: proc_id,
            authority_checks,
            authority_check_statements,
            sinks,
        });
    }
    out
}

/// Follows the calls from each entry point.
pub(crate) fn link(
    procedures: Vec<ProcedureSecurity>,
    references: &[Reference],
    entry_points: &[EntryPoint],
) -> SecurityFacts {
    let index: HashMap<(ObjectKey, Option<String>), &ProcedureSecurity> = procedures
        .iter()
        .map(|p| ((p.object.clone(), p.procedure.clone()), p))
        .collect();
    let mut calls: HashMap<Node, BTreeSet<Node>> = HashMap::new();
    for r in references {
        let Some(target) = &r.to.object else { continue };
        let callee = match (r.edge.as_str(), &r.to.member) {
            ("calls_static" | "calls_instance", Some(m)) => Some(format!("{}=>{m}", r.to.name)),
            ("calls_function" | "rfc", _) => Some(format!("FUNCTION {}", r.to.name)),
            ("calls_form", Some(m)) => Some(format!("FORM {m}")),
            ("submit" | "call_transaction", _) => None,
            _ => continue,
        };
        calls
            .entry((
                ObjectKey {
                    object_type: r.from.object_type.clone(),
                    name: r.from.name.clone(),
                },
                r.from.procedure.clone(),
            ))
            .or_default()
            .insert((target.clone(), callee));
    }
    // a call of an interface method goes to its implementations
    let mut implementations: HashMap<String, Vec<(ObjectKey, Option<String>)>> = HashMap::new();
    for p in &procedures {
        if let Some(id) = &p.procedure
            && let Some((_, method)) = id.split_once("=>")
            && method.contains('~')
        {
            implementations
                .entry(method.to_string())
                .or_default()
                .push((p.object.clone(), p.procedure.clone()));
        }
    }
    for r in references {
        if let (Some(m), true) = (
            &r.to.member,
            matches!(r.to.kind.as_str(), "interface" | "local_interface"),
        ) && let Some(targets) = implementations.get(&format!("{}~{m}", r.to.name))
        {
            calls
                .entry((
                    ObjectKey {
                        object_type: r.from.object_type.clone(),
                        name: r.from.name.clone(),
                    },
                    r.from.procedure.clone(),
                ))
                .or_default()
                .extend(targets.iter().cloned());
        }
    }
    let mut entries = Vec::new();
    for e in entry_points {
        let start = (e.object.clone(), e.procedure.clone());
        let mut checks = BTreeSet::new();
        let mut unguarded = BTreeSet::new();
        let mut tainted = BTreeSet::new();
        // (node, guarded on the path so far)
        let mut stack = vec![(start, false)];
        let mut seen: HashSet<((ObjectKey, Option<String>), bool)> = HashSet::new();
        while let Some((node, guarded)) = stack.pop() {
            if !seen.insert((node.clone(), guarded)) || seen.len() > 20_000 {
                continue;
            }
            let here = index.get(&node);
            let guarded_below = guarded || here.is_some_and(|p| !p.authority_checks.is_empty());
            if let Some(p) = here {
                checks.extend(p.authority_checks.iter().cloned());
                for s in &p.sinks {
                    let r = SinkRef {
                        file: p.file.clone(),
                        line: s.line,
                        kind: s.kind.clone(),
                        procedure: p.procedure.clone(),
                        tainted_by: s.tainted_by.clone(),
                    };
                    if !guarded && !s.guarded {
                        unguarded.insert(r.clone());
                    }
                    if s.dynamic
                        && matches!(s.tainted_by.as_str(), "parameter" | "selection_screen")
                    {
                        tainted.insert(r);
                    }
                }
            }
            for next in calls.get(&node).into_iter().flatten() {
                stack.push((next.clone(), guarded_below));
            }
        }
        entries.push(EntrySecurity {
            object: e.object.clone(),
            procedure: e.procedure.clone(),
            kind: e.kind.clone(),
            authority_checks: checks.into_iter().collect(),
            unguarded_sinks: unguarded.into_iter().collect(),
            tainted_sinks: tainted.into_iter().collect(),
        });
    }
    entries.sort();
    let mut procedures: Vec<ProcedureSecurity> = procedures
        .into_iter()
        .filter(|p| !p.sinks.is_empty() || !p.authority_checks.is_empty())
        .collect();
    procedures.sort();
    SecurityFacts {
        procedures,
        entry_points: entries,
    }
}
