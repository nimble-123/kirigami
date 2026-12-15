//! `begin_single_include`: `BEGIN OF` structures that only include one other.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "begin_single_include",
    title: "BEGIN contains single INCLUDE",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `TYPES BEGIN OF`, `DATA BEGIN OF` and `STATICS BEGIN OF` structures \
                  whose only content is one `INCLUDE TYPE` or `INCLUDE STRUCTURE`.",
    bad_example: "TYPES: BEGIN OF dummy1.\n  INCLUDE TYPE dselc.\nTYPES: END OF dummy1.",
    good_example: "DATA BEGIN OF foo.\n  DATA field TYPE i.\n  INCLUDE STRUCTURE dselc.\nDATA END OF foo.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BeginSingleInclude {}

struct Frame {
    kind: K,
    start: Span,
    children: usize,
    include: bool,
    occurs: bool,
}

impl Rule for BeginSingleInclude {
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
        let mut out = Vec::new();
        let mut stack: Vec<Frame> = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind().is_statement()).filter_map(Statement::cast) {
            let kind = stmt.kind();
            let tokens = stmt.tokens();
            let word = |i: usize| tokens.get(i).map(|t| t.text().to_ascii_uppercase()).unwrap_or_default();
            let structural = matches!(kind, K::TypesStmt | K::DataStmt | K::StaticsStmt);
            if structural && word(1) == "BEGIN" && word(2) == "OF" {
                if matches!(word(3).as_str(), "ENUM" | "MESH" | "COMMON") {
                    if let Some(top) = stack.last_mut() {
                        top.children += 1;
                    }
                    continue;
                }
                let Some(first) = tokens.first() else { continue };
                stack.push(Frame {
                    kind,
                    start: token_span(first),
                    children: 0,
                    include: false,
                    occurs: kind == K::DataStmt && tokens.iter().any(|t| t.text().eq_ignore_ascii_case("OCCURS")),
                });
                continue;
            }
            if structural && word(1) == "END" && word(2) == "OF" && stack.last().is_some_and(|f| f.kind == kind) {
                let Some(frame) = stack.pop() else { continue };
                if frame.children == 1 && frame.include && !frame.occurs {
                    let message = match frame.kind {
                        K::TypesStmt => "TYPE BEGIN with single INCLUDE",
                        K::DataStmt => "DATA BEGIN with single INCLUDE",
                        _ => "STATICS BEGIN with single INCLUDE",
                    };
                    out.push((frame.start, message));
                }
                if let Some(top) = stack.last_mut() {
                    top.children += 1;
                    top.include |= frame.include;
                }
                continue;
            }
            if let Some(top) = stack.last_mut() {
                top.children += 1;
                top.include |= kind == K::IncludeTypeStmt;
            }
        }
        // nested structures that start in the same chain report the same
        // place; abaplint reports it once
        out.dedup();
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(BeginSingleInclude);
