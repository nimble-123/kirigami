//! Metrics of methods, forms and function modules (FR-36).
//!
//! - `cyclomatic`: McCabe's number, one plus each decision: `IF`,
//!   `ELSEIF`, `WHEN` (not `WHEN OTHERS`), `DO`, `WHILE`, `LOOP`, a
//!   `SELECT` loop, `CHECK`, `CATCH`, each `WHEN` of `COND` and `SWITCH`,
//!   and each `AND`, `OR` and `EQUIV` of a logical expression.
//! - `cyclomatic_abaplint`: what the rule `cyclomatic_complexity` counts
//!   (abaplint's definition): `IF`, `ELSEIF`, `CASE`, `WHILE`, `LOOP`,
//!   `SELECT` loops, `CHECK`, `ASSERT`, `CATCH`, `CLEANUP` and `ENDAT`.
//! - `cognitive`: cognitive complexity after G. Ann Campbell: `IF`,
//!   `CASE`, the loops, `CATCH`, `AT` and `ON CHANGE` add one plus their
//!   nesting; `ELSEIF`
//!   and `ELSE` add one; each run of equal logical operators adds one.
//! - `max_nesting`: the deepest nesting of `IF`, `CASE`, loops, `CATCH`,
//!   `AT` and `ON CHANGE` blocks.
//! - `statements`: the statements of the body, as `method_length` counts
//!   them.
//! - `lines`: from the opening to the closing statement, both included.
//! - `parameters`: the parameters of the definition, where it is known.

use super::statements::counted;
use abap_syntax::{LineIndex, Span};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_parser::span_of;
use kirigami_semantic::symbols::opener_name;
use serde::{Deserialize, Serialize};

/// A method, form or function module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Procedure {
    /// `method`, `form` or `function`.
    pub kind: String,
    /// The class of a method, in upper case.
    pub class: Option<String>,
    /// In upper case; interface methods as `ZIF_A~RUN`.
    pub name: String,
    pub file: String,
    pub line: u32,
    pub end_line: u32,
    pub entry_point: Option<String>,
    /// `reachable`, `unreachable` or `unknown`.
    pub reachability: String,
    pub metrics: Metrics,
}

impl Procedure {
    /// The identity of the procedure in its object: `ZCL_A=>RUN`,
    /// `FORM F`, `FUNCTION Z_FM`.
    pub fn id(&self) -> String {
        procedure_id(&self.kind, self.class.as_deref(), &self.name)
    }
}

pub fn procedure_id(kind: &str, class: Option<&str>, name: &str) -> String {
    match (kind, class) {
        ("method", Some(c)) => format!("{c}=>{name}"),
        ("form", _) => format!("FORM {name}"),
        ("function", _) => format!("FUNCTION {name}"),
        (_, _) => name.to_string(),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metrics {
    pub cyclomatic: u32,
    pub cyclomatic_abaplint: u32,
    pub cognitive: u32,
    pub max_nesting: u32,
    pub statements: u32,
    pub lines: u32,
    pub parameters: Option<u32>,
}

/// The kind, class and name of a procedure block.
pub fn identify(block: &SyntaxNode) -> Option<(&'static str, Option<String>, String)> {
    let kind = match block.kind() {
        K::MethodBlock => "method",
        K::FormBlock => "form",
        K::FunctionBlock => "function",
        _ => return None,
    };
    let name = opener_name(block)?;
    let class = (kind == "method")
        .then(|| {
            block
                .ancestors()
                .find(|a| a.kind() == K::ClassImplementationBlock)
                .and_then(|c| opener_name(&c))
        })
        .flatten();
    Some((kind, class, name))
}

/// The procedures of a file with their metrics; `map` takes a span of the
/// analysed text back to the source of `lines`.
pub fn procedures(
    root: &SyntaxNode,
    lines: &LineIndex<'_>,
    map: &dyn Fn(Span) -> Span,
) -> Vec<Procedure> {
    let mut out = Vec::new();
    for block in root.descendants() {
        let Some((kind, class, name)) = identify(&block) else {
            continue;
        };
        let span = map(span_of(kirigami_parser::abap::ast::trimmed_range(&block)));
        let line = lines.position(span.start).line;
        let end_line = lines.position(span.end.max(span.start)).line;
        let mut walk = Walk::default();
        walk.block(&block, 0);
        let body = block.children().find(|n| n.kind() == K::Body);
        let statements = body.map_or(0, |b| counted(&b).count()) as u32;
        out.push(Procedure {
            kind: kind.to_string(),
            class,
            name,
            file: String::new(),
            line,
            end_line,
            entry_point: None,
            reachability: String::new(),
            metrics: Metrics {
                cyclomatic: 1 + cyclomatic(&block),
                cyclomatic_abaplint: cyclomatic_abaplint(&block),
                cognitive: walk.cognitive + logical_runs(&block),
                max_nesting: walk.max_nesting,
                statements,
                lines: end_line - line + 1,
                parameters: None,
            },
        });
    }
    out
}

/// What the rule `cyclomatic_complexity` counts.
pub fn cyclomatic_abaplint(block: &SyntaxNode) -> u32 {
    block
        .descendants()
        .filter(|n| match n.kind() {
            K::AssertStmt
            | K::CheckStmt
            | K::ElseIfStmt
            | K::IfStmt
            | K::WhileStmt
            | K::CaseStmt
            | K::CatchStmt
            | K::CleanupStmt
            | K::EndAtStmt
            | K::LoopStmt => true,
            K::SelectStmt => n.parent().is_some_and(|p| p.kind() == K::SelectBlock),
            _ => false,
        })
        .count() as u32
}

fn is_word(t: &kirigami_parser::abap::SyntaxToken, words: &[&str]) -> bool {
    t.kind() == K::Keyword && words.iter().any(|w| t.text().eq_ignore_ascii_case(w))
}

fn cyclomatic(block: &SyntaxNode) -> u32 {
    let decisions = block
        .descendants()
        .filter(|n| match n.kind() {
            K::IfStmt
            | K::ElseIfStmt
            | K::WhenStmt
            | K::WhenTypeStmt
            | K::DoStmt
            | K::WhileStmt
            | K::LoopStmt
            | K::LoopAtScreenStmt
            | K::CheckStmt
            | K::CatchStmt => true,
            K::SelectStmt => n.parent().is_some_and(|p| p.kind() == K::SelectBlock),
            _ => false,
        })
        .count() as u32;
    let tokens = block
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| {
            let parent = t.parent().map(|p| p.kind());
            (parent == Some(K::LogicalExpr) && is_word(t, &["AND", "OR", "EQUIV"]))
                || (parent == Some(K::ConstructorExpr) && is_word(t, &["WHEN"]))
        })
        .count() as u32;
    decisions + tokens
}

/// One per run of equal operators in each logical expression.
fn logical_runs(block: &SyntaxNode) -> u32 {
    let mut total = 0;
    for top in block.descendants().filter(|n| {
        n.kind() == K::LogicalExpr
            && !n
                .ancestors()
                .skip(1)
                .take_while(|a| !a.kind().is_statement())
                .any(|a| matches!(a.kind(), K::LogicalExpr | K::NotExpr | K::ParenExpr))
    }) {
        let ops: Vec<String> = top
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| {
                t.parent().is_some_and(|p| p.kind() == K::LogicalExpr)
                    && is_word(t, &["AND", "OR", "EQUIV"])
            })
            .map(|t| t.text().to_ascii_uppercase())
            .collect();
        let mut last: Option<&String> = None;
        for op in &ops {
            if last != Some(op) {
                total += 1;
            }
            last = Some(op);
        }
    }
    total
}

#[derive(Default)]
struct Walk {
    cognitive: u32,
    max_nesting: u32,
}

impl Walk {
    fn block(&mut self, node: &SyntaxNode, nesting: u32) {
        for child in node.children() {
            match child.kind() {
                K::IfBlock
                | K::CaseBlock
                | K::DoBlock
                | K::WhileBlock
                | K::LoopBlock
                | K::SelectBlock
                | K::ProvideBlock => {
                    self.cognitive += 1 + nesting;
                    self.max_nesting = self.max_nesting.max(nesting + 1);
                    self.block(&child, nesting + 1);
                }
                K::ElseIfClause | K::ElseClause => {
                    self.cognitive += 1;
                    self.block(&child, nesting);
                }
                K::TryBlock => self.block(&child, nesting),
                K::CatchClause => {
                    // TRY adds nothing and does not nest; each CATCH does
                    self.cognitive += 1 + nesting;
                    self.max_nesting = self.max_nesting.max(nesting + 1);
                    self.block(&child, nesting + 1);
                }
                K::AtBlock | K::OnChangeBlock | K::CatchSystemExceptionsBlock => {
                    self.cognitive += 1 + nesting;
                    self.max_nesting = self.max_nesting.max(nesting + 1);
                    self.block(&child, nesting + 1);
                }
                _ => self.block(&child, nesting),
            }
        }
    }
}
