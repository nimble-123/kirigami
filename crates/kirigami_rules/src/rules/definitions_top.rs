//! `definitions_top`: definitions at the top of `METHOD`, `FORM` and
//! `FUNCTION`.

use crate::util::{concat_tokens, has_syntax_errors, node_span, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "definitions_top",
    title: "Place definitions in top of routine",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Checks that definitions (`DATA`, `TYPES`, `CONSTANTS`, `STATICS`, \
                  `FIELD-SYMBOLS`) are placed at the beginning of `METHOD`s, `FORM`s and \
                  `FUNCTION`s; inline declarations `DATA(...)` are not checked. One finding \
                  per routine, at the first definition after another statement. Routines \
                  with a macro definition are skipped. The fix moves the definition behind \
                  the last definition at the top, together with all later definitions of the
                  routine.",
    bad_example: "FORM foo.\n  WRITE 'hello'.\n  DATA int TYPE i.\nENDFORM.",
    good_example: "FORM foo.\n  DATA int TYPE i.\n  WRITE 'hello'.\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DefinitionsTop {}

const DEFINITIONS: &[K] = &[K::DataStmt, K::TypesStmt, K::ConstantsStmt, K::StaticsStmt];

/// A unit of a routine as abaplint's structures see it.
enum Item {
    Statement(Statement),
    /// `BEGIN OF … END OF` of `DATA`, `TYPES`, `CONSTANTS` or `STATICS`:
    /// its statements.
    Structure(Vec<Statement>),
    /// `TYPES BEGIN OF ENUM … END OF ENUM`: no definition for abaplint.
    Enum,
    Nested(SyntaxNode),
    Macro,
}

fn words(stmt: &Statement) -> Vec<String> {
    stmt.syntax()
        .children()
        .find(|n| n.kind() == K::Declaration)
        .map(|d| {
            d.children_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| !t.kind().is_trivia())
                .take(3)
                .map(|t| t.text().to_ascii_uppercase())
                .collect()
        })
        .unwrap_or_default()
}

fn begins(stmt: &Statement) -> bool {
    let w = words(stmt);
    DEFINITIONS.contains(&stmt.kind()) && w.len() >= 2 && w[0] == "BEGIN" && w[1] == "OF"
}

fn ends(stmt: &Statement) -> bool {
    let w = words(stmt);
    DEFINITIONS.contains(&stmt.kind()) && w.len() >= 2 && w[0] == "END" && w[1] == "OF"
}

fn is_enum(stmt: &Statement) -> bool {
    words(stmt).get(2).is_some_and(|w| w == "ENUM")
}

/// The statements of a node in order, chain parts one by one, and the
/// nested blocks and clauses.
fn units(node: &SyntaxNode) -> Vec<Result<Statement, SyntaxNode>> {
    let mut out = Vec::new();
    for child in node.children() {
        if child.kind() == K::ChainStmt {
            out.extend(child.children().filter_map(Statement::cast).map(Ok));
        } else if let Some(stmt) = Statement::cast(child.clone()) {
            out.push(Ok(stmt));
        } else if child.kind() != K::ChainHead {
            out.push(Err(child));
        }
    }
    out
}

fn items(node: &SyntaxNode) -> Vec<Item> {
    let units = units(node);
    let mut out = Vec::new();
    let mut i = 0;
    while i < units.len() {
        match &units[i] {
            Err(n) if n.kind() == K::DefineBlock => out.push(Item::Macro),
            Err(n) => out.push(Item::Nested(n.clone())),
            Ok(stmt) if begins(stmt) => {
                // up to the matching END OF
                let mut depth = 0;
                let mut end = None;
                for (j, u) in units.iter().enumerate().skip(i) {
                    let Ok(s) = u else { break };
                    if begins(s) {
                        depth += 1;
                    } else if ends(s) {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(j);
                            break;
                        }
                    }
                }
                match end {
                    Some(end) => {
                        if is_enum(stmt) {
                            out.push(Item::Enum);
                        } else {
                            out.push(Item::Structure(
                                units[i..=end].iter().filter_map(|u| u.as_ref().ok().cloned()).collect(),
                            ));
                        }
                        i = end;
                    }
                    None => out.push(Item::Statement(stmt.clone())),
                }
            }
            Ok(stmt) => out.push(Item::Statement(stmt.clone())),
        }
        i += 1;
    }
    out
}

/// The period or comma that ends a statement.
fn terminator(stmt: &Statement) -> Option<SyntaxToken> {
    let node = stmt.syntax();
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Period)
        .or_else(|| {
            node.siblings_with_tokens(rowan::Direction::Next)
                .skip(1)
                .filter_map(|e| e.into_token())
                .find(|t| matches!(t.kind(), K::Comma | K::Period))
        })
}

fn end_of(stmt: &Statement) -> u32 {
    terminator(stmt).map_or(node_span(stmt.syntax()).end, |t| u32::from(t.text_range().end()))
}

fn is_inline_data(stmt: &Statement) -> bool {
    stmt.kind() == K::AssignmentStmt && concat_tokens(stmt).to_ascii_uppercase().starts_with("DATA(")
}

#[derive(PartialEq)]
enum Mode {
    Definition,
    After,
    Ignore,
}

struct Walk<'a> {
    text: &'a str,
    mode: Mode,
    move_to: u32,
    /// The definitions after other statements, in order; the first is
    /// reported.
    moves: Vec<Move>,
}

enum Move {
    Statement(Statement),
    /// A `BEGIN OF … END OF`; `false` if it ends with a comma, then it is
    /// not moved.
    Structure(Vec<Statement>, bool),
}

impl Move {
    fn first(&self) -> &Statement {
        match self {
            Move::Statement(s) => s,
            Move::Structure(stmts, _) => &stmts[0],
        }
    }

    fn movable(&self) -> bool {
        !matches!(self, Move::Structure(_, false))
    }

    fn chain(&self) -> Option<SyntaxNode> {
        self.first().chain().map(|c| c.syntax().clone())
    }
}

impl Walk<'_> {
    /// Walks the items; `false` once a macro definition stops the walk.
    fn walk(&mut self, node: &SyntaxNode) -> bool {
        for item in items(node) {
            match item {
                Item::Structure(stmts) => {
                    if self.mode == Mode::After {
                        let movable = terminator(&stmts[stmts.len() - 1]).is_some_and(|t| t.kind() == K::Period);
                        self.moves.push(Move::Structure(stmts, movable));
                    } else {
                        self.move_to = end_of(&stmts[stmts.len() - 1]);
                    }
                }
                Item::Statement(stmt)
                    if DEFINITIONS.contains(&stmt.kind())
                        || stmt.kind() == K::FieldSymbolStmt
                        || is_inline_data(&stmt) =>
                {
                    if self.mode == Mode::After {
                        if !is_inline_data(&stmt) {
                            self.moves.push(Move::Statement(stmt));
                        }
                    } else {
                        self.move_to = end_of(&stmt);
                    }
                }
                Item::Macro => {
                    self.mode = Mode::Ignore;
                    return false;
                }
                Item::Statement(stmt)
                    if matches!(stmt.kind(), K::FormStmt | K::MethodStmt | K::FunctionStmt) => {}
                Item::Statement(_) | Item::Enum => {
                    if self.mode == Mode::Definition {
                        self.mode = Mode::After;
                    }
                }
                Item::Nested(n) => {
                    if !self.walk(&n) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn indentation(&self, stmt: &Statement) -> String {
        let start = statement_span(stmt).start as usize;
        let line_start = self.text[..start].rfind('\n').map_or(0, |i| i + 1);
        " ".repeat(self.text[line_start..start].chars().count())
    }

    /// One fix that moves every later definition too, so that one `fix`
    /// leaves no finding behind; `None` if the reported one cannot move.
    fn fix(&self) -> Option<Vec<TextEdit>> {
        if !self.moves.first()?.movable() {
            return None;
        }
        // a chain is deleted whole if all its parts move, else only its
        // first moving part moves now
        let mut taken: Vec<&Move> = Vec::new();
        let mut chains: Vec<SyntaxNode> = Vec::new();
        for m in self.moves.iter().filter(|m| m.movable()) {
            match m.chain() {
                Some(chain) if chains.contains(&chain) => {}
                Some(chain) => {
                    chains.push(chain);
                    taken.push(m);
                }
                None => taken.push(m),
            }
        }
        let mut whole = Vec::new();
        for chain in &chains {
            let parts = chain.children().filter(|n| n.kind().is_statement()).count();
            let moved: usize = self
                .moves
                .iter()
                .filter(|m| m.movable() && m.chain().as_ref() == Some(chain))
                .map(|m| match m {
                    Move::Statement(_) => 1,
                    Move::Structure(stmts, _) => stmts.len(),
                })
                .sum();
            if moved == parts {
                whole.push(chain.clone());
            }
        }
        let mut insert = String::new();
        let mut edits = Vec::new();
        for m in self.moves.iter().filter(|m| m.movable()) {
            let chain = m.chain();
            let in_whole = chain.as_ref().is_some_and(|c| whole.contains(c));
            if !in_whole && !taken.iter().any(|t| std::ptr::eq(*t, m)) {
                continue;
            }
            match m {
                Move::Statement(stmt) => {
                    insert.push_str(&format!("\n{}{}.", self.indentation(stmt), concat_tokens(stmt)));
                    if !in_whole {
                        edits.push(delete_part(self.text, stmt));
                    }
                }
                Move::Structure(stmts, _) => {
                    for s in stmts {
                        insert.push_str(&format!("\n{}.", concat_tokens(s)));
                    }
                    if !in_whole {
                        let first = statement_span(&stmts[0]).start;
                        let last = end_of(&stmts[stmts.len() - 1]);
                        edits.push(crate::util::delete_statement(self.text, Span::new(first, last)));
                    }
                }
            }
        }
        for chain in &whole {
            edits.push(crate::util::delete_statement(self.text, node_span(chain)));
        }
        edits.push(TextEdit::insert(self.move_to, insert));
        Some(edits)
    }
}

/// Deletes a statement, of a chain only its part.
fn delete_part(text: &str, stmt: &Statement) -> TextEdit {
    let Some(chain) = stmt.chain() else {
        return crate::util::delete_statement(text, node_span(stmt.syntax()));
    };
    let parts: Vec<Statement> = chain.parts().collect();
    let Some(i) = parts.iter().position(|p| p.syntax() == stmt.syntax()) else {
        return crate::util::delete_statement(text, node_span(stmt.syntax()));
    };
    if parts.len() == 1 {
        return crate::util::delete_statement(text, node_span(chain.syntax()));
    }
    let own = node_span(stmt.syntax());
    if i + 1 == parts.len() {
        // the last part: from the comma before it
        let comma = terminator(&parts[i - 1]).map_or(own.start, |t| u32::from(t.text_range().start()));
        TextEdit::delete(Span::new(comma, own.end))
    } else {
        TextEdit::delete(Span::new(own.start, node_span(parts[i + 1].syntax()).start))
    }
}

impl Rule for DefinitionsTop {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        if has_syntax_errors(cx) {
            return;
        }
        let routines: Vec<SyntaxNode> = file
            .syntax()
            .descendants()
            .filter(|n| matches!(n.kind(), K::FormBlock | K::MethodBlock | K::FunctionBlock))
            .collect();
        for routine in routines {
            let Some(first) = routine.children().find_map(Statement::cast) else { continue };
            let mut walk = Walk {
                text: cx.text(),
                mode: Mode::Definition,
                move_to: end_of(&first),
                moves: Vec::new(),
            };
            walk.walk(&routine);
            let Some(reported) = walk.moves.first() else { continue };
            let span = statement_span(reported.first());
            match walk.fix() {
                Some(edits) => cx.report_with_fix(
                    span,
                    "Reorder definitions to top of routine",
                    Fix::safe("Move the definitions to the top", edits),
                ),
                None => cx.report(span, "Reorder definitions to top of routine"),
            }
        }
    }
}

declare_rule!(DefinitionsTop);
