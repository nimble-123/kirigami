//! `wrong_abapdoc_position`: ABAP Doc that documents nothing where it
//! stands.

use crate::util::{StreamItem, statement_stream, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "wrong_abapdoc_position",
    title: "Wrong ABAP Doc position",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "ABAP Doc documents the declaration right after it; elsewhere it is ignored. \
                  Reported: ABAP Doc in front of a chained keyword instead of after the colon, \
                  inside a statement, in front of `ENDCLASS`, `ENDINTERFACE` or a section, in \
                  front of `INTERFACES`, `DEFERRED` or `LOCAL FRIENDS`, and ABAP Doc separated \
                  from its declaration by a blank line or a normal comment. Only class \
                  definitions and interfaces are checked, and the ABAP Doc right in front of \
                  them. The fix for a blank line deletes it.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! Navigation modes\n    CONSTANTS:\n      BEGIN OF cs_nav_mode,\n        back TYPE i VALUE 1,\n      END OF cs_nav_mode.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    CONSTANTS:\n      \"! Navigation modes\n      BEGIN OF cs_nav_mode,\n        back TYPE i VALUE 1,\n      END OF cs_nav_mode.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WrongAbapdocPosition {}

/// One entry of abaplint's statement list, with what the rule needs.
struct Item {
    stmt: Option<Statement>,
    abapdoc: bool,
    start: u32,
    end: u32,
    span: Span,
}

impl Item {
    fn kind(&self) -> Option<K> {
        self.stmt.as_ref().map(|s| s.kind())
    }
}

fn colon(stmt: &Statement) -> Option<SyntaxToken> {
    stmt.chain()?
        .syntax()
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Colon)
}

/// Pragmas written in front of the statement, which the parser keeps
/// outside of it (`##NEEDED` on the line above `DATA`).
fn leading_pragmas(stmt: &Statement) -> Vec<SyntaxToken> {
    let mut out = Vec::new();
    let mut prev = stmt.syntax().first_token().and_then(|t| t.prev_token());
    while let Some(t) = prev {
        if t.kind() == K::Pragma {
            out.push(t.clone());
        } else if !t.kind().is_trivia() {
            break;
        }
        prev = t.prev_token();
    }
    out
}

fn declaration_only(kind: Option<K>) -> bool {
    matches!(kind, Some(K::ClassDeferredStmt | K::ClassLocalFriendsStmt | K::InterfaceDeferredStmt))
}

impl Rule for WrongAbapdocPosition {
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
        let lines = cx.file.lines;
        let row = |offset: u32| lines.line_of(offset) as u32;
        let items: Vec<Item> = statement_stream(file.syntax())
            .into_iter()
            .filter_map(|i| match i {
                StreamItem::Comment(t) => {
                    let span = token_span(&t);
                    Some(Item {
                        stmt: None,
                        abapdoc: t.text().starts_with("\"!"),
                        start: span.start,
                        end: span.end,
                        span,
                    })
                }
                StreamItem::Statement(n) => {
                    let stmt = Statement::cast(n.clone())?;
                    let start = stmt
                        .tokens()
                        .first()
                        .map_or(u32::from(n.text_range().start()), |t| u32::from(t.text_range().start()));
                    // the terminator: a period or, in a chain, the comma behind the part
                    let mut end = n
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .last()
                        .map_or(start, |t| u32::from(t.text_range().end()));
                    if stmt.chain().is_some() {
                        let mut next = n.next_sibling_or_token();
                        while let Some(e) = next {
                            if matches!(e.kind(), K::Comma | K::Period) {
                                end = u32::from(e.text_range().end());
                                break;
                            }
                            if e.as_node().is_some() {
                                break;
                            }
                            next = e.next_sibling_or_token();
                        }
                    }
                    Some(Item {
                        stmt: Some(stmt),
                        abapdoc: false,
                        start,
                        end,
                        span: Span::new(start, end),
                    })
                }
            })
            .collect();
        let mut out: Vec<(Span, String, Option<TextEdit>)> = Vec::new();
        let mut definition = false;
        for (i, item) in items.iter().enumerate() {
            match item.kind() {
                Some(K::ClassDefinitionStmt | K::InterfaceStmt) => {
                    definition = true;
                    continue;
                }
                Some(K::EndClassStmt | K::EndInterfaceStmt) => {
                    definition = false;
                    continue;
                }
                _ => {}
            }
            if !item.abapdoc {
                continue;
            }
            if i > 0 && items[i - 1].abapdoc && row(items[i - 1].start) + 1 == row(item.start) {
                continue;
            }
            let Some(j) = (i + 1..items.len()).find(|&j| items[j].stmt.is_some()) else { continue };
            let next = &items[j];
            let next_stmt = next.stmt.as_ref().expect("a statement");
            if !definition
                && !matches!(next.kind(), Some(K::ClassDefinitionStmt | K::InterfaceStmt))
                && !declaration_only(next.kind())
            {
                continue;
            }
            let colon = colon(next_stmt).map(|t| token_span(&t).start);
            let member = colon.and_then(|c| {
                next_stmt
                    .tokens()
                    .iter()
                    .map(|t| u32::from(t.text_range().start()))
                    .find(|&s| s > c)
            });
            let next_row = match (colon, member) {
                (Some(c), Some(m)) if item.start > c && m > item.start => row(m),
                _ => next_stmt
                    .pragmas()
                    .iter()
                    .chain(leading_pragmas(next_stmt).iter())
                    .map(|p| row(token_span(p).start))
                    .chain([row(next.start)])
                    .min()
                    .unwrap_or(0),
            };
            let trailing = i > 0 && row(items[i - 1].end) == row(item.start);
            let mut last = item;
            let mut separator = None;
            let mut fix = None;
            let line_start = |r: u32| lines.line_range(r as usize).start as u32;
            if !trailing {
                for s in &items[i + 1..j] {
                    if row(s.start) >= next_row {
                        break;
                    } else if row(s.start) > row(last.end) + 1 {
                        separator = Some("a blank line");
                        if s.abapdoc {
                            let span = Span::new(line_start(row(last.end) + 1), line_start(row(s.start)));
                            fix = Some(TextEdit::delete(span));
                        }
                        break;
                    } else if !s.abapdoc {
                        separator = Some("a comment");
                        break;
                    }
                    last = s;
                }
            }
            if separator.is_none() && !trailing && next_row > row(last.end) + 1 {
                separator = Some("a blank line");
                let span = Span::new(line_start(row(last.end) + 1), line_start(next_row));
                fix = Some(TextEdit::delete(span));
            }
            let message = match next.kind() {
                Some(
                    K::EndClassStmt
                    | K::EndInterfaceStmt
                    | K::PublicSectionStmt
                    | K::ProtectedSectionStmt
                    | K::PrivateSectionStmt,
                ) => Some("ABAP Doc does not document anything, move or delete it"),
                Some(K::InterfacesStmt) => Some("No ABAP Doc comments are possible for INTERFACES, use a normal comment"),
                k if declaration_only(k) => {
                    Some("No ABAP Doc comments are possible for DEFERRED or LOCAL FRIENDS, use a normal comment")
                }
                _ => match colon {
                    None => (item.start > next.start)
                        .then_some("ABAP Doc inside statement, move it in front of the statement"),
                    Some(c) if item.start < c => {
                        Some("ABAP Doc in front of chained statement, move it after the colon")
                    }
                    Some(_) => member.filter(|&m| item.start > m).map(|_| {
                        "ABAP Doc inside statement, move it in front of the chained declaration"
                    }),
                },
            };
            match (message, separator) {
                (Some(m), _) => out.push((item.span, m.to_string(), None)),
                (None, Some(sep)) => {
                    out.push((item.span, format!("ABAP Doc is separated from its declaration by {sep}"), fix))
                }
                _ => {}
            }
        }
        for (span, message, fix) in out {
            match fix {
                Some(edit) => cx.report_with_fix(span, message, Fix::safe("Delete the blank lines", vec![edit])),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(WrongAbapdocPosition);
