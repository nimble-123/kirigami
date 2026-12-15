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
                  the last definition at the top.",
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
}

struct Found {
    span: Span,
    fix: Option<Vec<TextEdit>>,
}

impl Walk<'_> {
    fn walk(&mut self, node: &SyntaxNode) -> Option<Found> {
        for item in items(node) {
            match item {
                Item::Structure(stmts) => {
                    let (first, last) = (&stmts[0], &stmts[stmts.len() - 1]);
                    if self.mode == Mode::After {
                        let fix = terminator(last)
                            .filter(|t| t.kind() == K::Period)
                            .map(|_| self.structure_fix(&stmts));
                        return Some(Found {
                            span: statement_span(first),
                            fix,
                        });
                    }
                    self.move_to = end_of(last);
                }
                Item::Statement(stmt)
                    if DEFINITIONS.contains(&stmt.kind())
                        || stmt.kind() == K::FieldSymbolStmt
                        || is_inline_data(&stmt) =>
                {
                    if self.mode == Mode::After {
                        if !is_inline_data(&stmt) {
                            return Some(Found {
                                span: statement_span(&stmt),
                                fix: Some(self.statement_fix(&stmt)),
                            });
                        }
                    } else {
                        self.move_to = end_of(&stmt);
                    }
                }
                Item::Macro => {
                    self.mode = Mode::Ignore;
                    return None;
                }
                Item::Statement(stmt)
                    if matches!(stmt.kind(), K::FormStmt | K::MethodStmt | K::FunctionStmt) => {}
                Item::Statement(_) | Item::Enum => {
                    if self.mode == Mode::Definition {
                        self.mode = Mode::After;
                    }
                }
                Item::Nested(n) => {
                    if let Some(found) = self.walk(&n) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    fn indentation(&self, stmt: &Statement) -> String {
        let start = statement_span(stmt).start as usize;
        let line_start = self.text[..start].rfind('\n').map_or(0, |i| i + 1);
        " ".repeat(self.text[line_start..start].chars().count())
    }

    fn statement_fix(&self, stmt: &Statement) -> Vec<TextEdit> {
        let insert = format!("\n{}{}.", self.indentation(stmt), concat_tokens(stmt));
        let mut edits = vec![TextEdit::insert(self.move_to, insert)];
        edits.push(delete_part(self.text, stmt));
        edits
    }

    fn structure_fix(&self, stmts: &[Statement]) -> Vec<TextEdit> {
        let lines: Vec<String> = stmts.iter().map(|s| format!("{}.", concat_tokens(s))).collect();
        let first = statement_span(&stmts[0]).start;
        let last = end_of(&stmts[stmts.len() - 1]);
        vec![
            TextEdit::insert(self.move_to, format!("\n{}", lines.join("\n"))),
            crate::util::delete_statement(self.text, Span::new(first, last)),
        ]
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
            };
            if let Some(found) = walk.walk(&routine) {
                match found.fix {
                    Some(edits) => cx.report_with_fix(
                        found.span,
                        "Reorder definitions to top of routine",
                        Fix::safe("Move the definition to the top", edits),
                    ),
                    None => cx.report(found.span, "Reorder definitions to top of routine"),
                }
            }
        }
    }
}

declare_rule!(DefinitionsTop);
