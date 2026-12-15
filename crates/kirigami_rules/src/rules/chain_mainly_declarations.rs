//! `chain_mainly_declarations`: chained statements other than declarations
//! and a few simple statements.

use crate::util::{join_tokens, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "chain_mainly_declarations",
    title: "Chain mainly declarations",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports chained statements (`A: b, c.`) other than declarations and the \
                  statements the options allow. The fix writes one statement per part.",
    bad_example: "CALL METHOD: bar.",
    good_example: "CALL METHOD bar.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "definitions", description: "Allow declarations to be chained (default on)." },
        OptionDoc { name: "write", description: "Allow `WRITE` to be chained (default on)." },
        OptionDoc { name: "move", description: "Allow `MOVE` and assignments to be chained (default on)." },
        OptionDoc { name: "refresh", description: "Allow `REFRESH` to be chained (default on)." },
        OptionDoc { name: "unassign", description: "Allow `UNASSIGN` to be chained (default on)." },
        OptionDoc { name: "clear", description: "Allow `CLEAR` to be chained (default on)." },
        OptionDoc { name: "hide", description: "Allow `HIDE` to be chained (default on)." },
        OptionDoc { name: "free", description: "Allow `FREE` to be chained (default on)." },
        OptionDoc { name: "include", description: "Allow `INCLUDE` to be chained (default on)." },
        OptionDoc { name: "check", description: "Allow `CHECK` to be chained (default on)." },
        OptionDoc { name: "sort", description: "Allow `SORT` to be chained (default on)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChainMainlyDeclarations {
    pub definitions: bool,
    pub write: bool,
    #[serde(rename = "move")]
    pub move_: bool,
    pub refresh: bool,
    pub unassign: bool,
    pub clear: bool,
    pub hide: bool,
    pub free: bool,
    pub include: bool,
    pub check: bool,
    pub sort: bool,
}

impl Default for ChainMainlyDeclarations {
    fn default() -> ChainMainlyDeclarations {
        ChainMainlyDeclarations {
            definitions: true,
            write: true,
            move_: true,
            refresh: true,
            unassign: true,
            clear: true,
            hide: true,
            free: true,
            include: true,
            check: true,
            sort: true,
        }
    }
}

fn is_definition(kind: K) -> bool {
    matches!(
        kind,
        K::ClassDataStmt
            | K::StaticsStmt
            | K::LocalStmt
            | K::ConstantsStmt
            | K::ControlsStmt
            | K::ParametersStmt
            | K::SelectOptionsStmt
            | K::SelectionScreenStmt
            | K::AliasesStmt
            | K::TablesStmt
            | K::MethodsStmt
            | K::ClassMethodsStmt
            | K::InterfacesStmt
            | K::TypesStmt
            | K::EventsStmt
            | K::ClassEventsStmt
            | K::RangesStmt
            | K::TypePoolsStmt
            | K::FieldSymbolStmt
            | K::NodesStmt
            | K::DataStmt
    )
}

impl ChainMainlyDeclarations {
    fn allowed(&self, kind: K) -> bool {
        (self.definitions && is_definition(kind))
            || (self.write && kind == K::WriteStmt)
            || (self.move_ && matches!(kind, K::MoveStmt | K::AssignmentStmt))
            || (self.refresh && kind == K::RefreshStmt)
            || (self.unassign && kind == K::UnassignStmt)
            || (self.clear && kind == K::ClearStmt)
            || (self.hide && kind == K::HideStmt)
            || (self.free && kind == K::FreeStmt)
            || (self.include && kind == K::IncludeStmt)
            || (self.check && kind == K::CheckStmt)
            || (self.sort && kind == K::SortStmt)
    }
}

/// `BEGIN OF` or `END OF` of a structure: abaplint offers no fix for it.
fn is_structure(stmt: &Statement) -> bool {
    let tokens = stmt.tokens();
    tokens.len() > 2
        && matches!(tokens[1].text().to_ascii_uppercase().as_str(), "BEGIN" | "END")
        && tokens[2].text().eq_ignore_ascii_case("OF")
}

/// One statement per part: the colon goes, each comma becomes a period and
/// the next part gets the chain head, on a line of its own.
fn unchain(chain: &SyntaxNode, text: &str, indent: usize) -> Option<Vec<TextEdit>> {
    let head = chain.children().find(|n| n.kind() == K::ChainHead)?;
    let head_text = join_tokens(
        &head
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia())
            .collect::<Vec<_>>(),
    );
    let mut edits = Vec::new();
    let mut pending_comma: Option<Span> = None;
    for e in chain.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if t.kind() == K::Colon => {
                let span = token_span(&t);
                let after = &text[span.end as usize..];
                let blank = after.len() - after.trim_start().len();
                let next = after[blank..].chars().next();
                if after[..blank].contains('\n') && !matches!(next, Some('"' | '*')) {
                    // the first part moves up behind the head
                    edits.push(TextEdit::replace(Span::new(span.start, span.end + blank as u32), " "));
                } else {
                    let replacement = if blank > 0 { "" } else { " " };
                    edits.push(TextEdit::replace(span, replacement.to_string()));
                }
            }
            rowan::NodeOrToken::Token(t) if t.kind() == K::Comma => {
                let span = token_span(&t);
                edits.push(TextEdit::replace(span, ".".to_string()));
                pending_comma = Some(span);
            }
            rowan::NodeOrToken::Node(n) if n.kind().is_statement() => {
                let Some(comma) = pending_comma.take() else { continue };
                let start: u32 = kirigami_parser::abap::ast::trimmed_range(&n).start().into();
                let gap = &text[comma.end as usize..start as usize];
                if let Some(newline) = gap.rfind('\n') {
                    // the part's own line, indented like the chain
                    let line_start = comma.end + newline as u32 + 1;
                    edits.push(TextEdit::replace(
                        Span::new(line_start, start),
                        format!("{}{head_text} ", " ".repeat(indent)),
                    ));
                } else if gap.trim().is_empty() {
                    edits.push(TextEdit::replace(
                        Span::new(comma.end, start),
                        format!("\n{}{head_text} ", " ".repeat(indent)),
                    ));
                } else {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some(edits)
}

impl Rule for ChainMainlyDeclarations {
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
        let text = cx.text();
        let lines = cx.file.lines;
        let mut out = Vec::new();
        for chain in file.syntax().descendants().filter(|n| n.kind() == K::ChainStmt) {
            let parts: Vec<Statement> =
                chain.children().filter(|n| n.kind().is_statement()).filter_map(Statement::cast).collect();
            if parts.iter().all(|p| self.allowed(p.kind())) {
                continue;
            }
            let Some(first) = parts.first().and_then(|p| p.tokens().into_iter().next()) else { continue };
            let span = token_span(&first);
            let column = lines.position(span.start).column - 1;
            let fix = if parts.iter().any(is_structure) {
                None
            } else {
                unchain(&chain, text, column as usize)
            };
            out.push((span, fix));
        }
        for (span, fix) in out {
            match fix {
                Some(edits) => cx.report_with_fix(span, "Chain mainly declarations", Fix::safe("Unchain", edits)),
                None => cx.report(span, "Chain mainly declarations"),
            }
        }
    }
}

declare_rule!(ChainMainlyDeclarations);
