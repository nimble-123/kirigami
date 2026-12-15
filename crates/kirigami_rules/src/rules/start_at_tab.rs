//! `start_at_tab`: statements start at a tab position (an odd column).

use crate::util::{OpaqueKind, opaque_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "start_at_tab",
    title: "Start at tab",
    group: Group::Styleguide,
    tags: &[Tag::Whitespace, Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports statements that start in an even column, that is not at a tab \
                  position of two spaces. Lines with tabs (see `contains_tab`) and the \
                  components of `TYPES BEGIN OF` are skipped; at most 100 findings per file.",
    bad_example: " WRITE a.",
    good_example: "  WRITE a.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartAtTab {}

impl Rule for StartAtTab {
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
        let mut in_type = false;
        let mut previous: Option<u32> = None;
        let mut count = 0;
        for stmt in file.statements() {
            if stmt.kind() == K::TypesStmt {
                let decl = stmt.syntax().children().find_map(Declaration::cast).filter(|d| {
                    !["ENUM", "MESH"].iter().any(|w| crate::util::direct_keyword(d.syntax(), w).is_some())
                });
                match decl {
                    Some(d) if d.is_begin() => in_type = true,
                    Some(d) if d.is_end() => in_type = false,
                    _ if in_type => continue,
                    _ => {}
                }
            } else if in_type {
                continue;
            }
            // abaplint's statement starts at a leading pragma too
            let mut pragma = None;
            let mut e = stmt.syntax().prev_sibling_or_token();
            while let Some(t) = e.and_then(|e| e.into_token()) {
                match t.kind() {
                    K::Whitespace | K::Newline => {}
                    K::Pragma => pragma = Some(u32::from(t.text_range().start())),
                    _ => break,
                }
                e = t.prev_sibling_or_token();
            }
            let own = statement_span(&stmt).start;
            let mut starts = vec![pragma.map_or(own, |p| p.min(own))];
            if stmt.kind() == K::DefineStmt {
                starts.extend(macro_statements(&stmt));
            }
            for start in starts {
                let pos = lines.position(start);
                if previous == Some(pos.line) {
                    continue;
                }
                let row = lines.line_text(pos.line as usize - 1);
                if !(pos.column - 1).is_multiple_of(2) && !row.contains('\t') {
                    cx.report(Span::empty(start), "Start statement at tab position");
                    count += 1;
                    if count >= 100 {
                        return;
                    }
                }
                previous = Some(pos.line);
            }
        }
    }
}

/// Where the statements of a macro body start: abaplint parses the body
/// into statements ended by `.`.
fn macro_statements(define: &kirigami_parser::abap::ast::Statement) -> Vec<u32> {
    let Some(body) = define
        .syntax()
        .next_sibling_or_token()
        .and_then(|e| e.into_token())
        .filter(|t| t.kind() == K::Opaque)
    else {
        return Vec::new();
    };
    let base: u32 = body.text_range().start().into();
    let mut out = Vec::new();
    let mut open = false;
    for (start, _, kind) in opaque_tokens(body.text()) {
        match kind {
            OpaqueKind::Comment => {}
            OpaqueKind::Punctuation if body.text().as_bytes()[start] == b'.' => {
                if !open {
                    out.push(base + start as u32);
                }
                open = false;
            }
            _ => {
                if !open {
                    out.push(base + start as u32);
                    open = true;
                }
            }
        }
    }
    out
}

declare_rule!(StartAtTab);
