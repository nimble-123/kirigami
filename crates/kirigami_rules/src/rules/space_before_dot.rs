//! `space_before_dot`: whitespace before `.` or `,`.

use crate::util::{OpaqueKind, global_class, green_tokens, is_exception_class, opaque_tokens};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "space_before_dot",
    title: "Space before dot",
    group: Group::Styleguide,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports whitespace between a token and the `.` or `,` after it. With \
                  `ignore_global_definition`, the definition part of a global class or \
                  interface is skipped.",
    bad_example: "WRITE bar .",
    good_example: "WRITE bar.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "ignore_global_definition",
            description: "Skip everything up to the first `ENDCLASS` or `ENDINTERFACE`.",
        },
        OptionDoc {
            name: "ignore_exceptions",
            description: "With `ignore_global_definition`, skip global exception classes.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpaceBeforeDot {
    pub ignore_global_definition: bool,
    pub ignore_exceptions: bool,
}

impl Default for SpaceBeforeDot {
    fn default() -> SpaceBeforeDot {
        SpaceBeforeDot {
            ignore_global_definition: true,
            ignore_exceptions: true,
        }
    }
}

impl Rule for SpaceBeforeDot {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        let lines = cx.file.lines;
        let mut start_row = 0;
        if self.ignore_global_definition {
            let object_type = cx
                .registry
                .object_of(cx.file.id)
                .map(|o| cx.registry.object(o).object_type.as_str());
            let end = match object_type {
                Some("CLAS") => {
                    if self.ignore_exceptions
                        && global_class(cx).is_some_and(|d| is_exception_class(cx.registry, d))
                    {
                        return;
                    }
                    Some(K::EndClassStmt)
                }
                Some("INTF") => Some(K::EndInterfaceStmt),
                _ => None,
            };
            if let Some(end) = end
                && let Some(stmt) = file.statements().find(|s| s.kind() == end)
            {
                let first = crate::util::first_token_span(&stmt).start;
                start_row = lines.position(first).line;
            }
        }
        // the previous token: column after its end and line
        let mut prev: Option<(u32, u32, u32)> = None;
        let mut found = Vec::new();
        let mut tokens: Vec<(u32, u32, u32, bool)> = Vec::new();
        green_tokens(file.syntax(), |t| {
            if matches!(t.kind, K::Whitespace | K::Newline) {
                return;
            }
            if t.kind == K::Opaque {
                if t.parent == K::DefineBlock {
                    for (start, len, kind) in opaque_tokens(t.text) {
                        let text = &t.text[start..start + len];
                        tokens.push((t.start + start as u32, len as u32, js(text), kind == OpaqueKind::Punctuation));
                    }
                }
                return;
            }
            tokens.push((t.start, t.text.len() as u32, js(t.text), matches!(t.kind, K::Period | K::Comma)));
        });
        for (start, len, width, punctuation) in tokens {
            let t_start = start;
            let pos = lines.position(t_start);
            let end = t_start + len;
            let end_column = pos.column + width;
            if pos.line >= start_row
                && punctuation
                && let Some((pend, pcol, pline)) = prev
                && pcol < pos.column
            {
                let span = if pline == pos.line {
                    Span::new(pend, t_start)
                } else {
                    let line_start = lines.line_range(pos.line as usize - 1).start as u32;
                    Span::new((line_start + pcol - 1).min(t_start), t_start)
                };
                found.push((span, pline == pos.line));
            }
            prev = Some((end, end_column, pos.line));
        }
        for (span, same_line) in found {
            let message = "Remove space before \",\" or \".\"";
            if same_line {
                cx.report_with_fix(span, message, Fix::safe("Remove space", vec![TextEdit::delete(span)]));
            } else {
                cx.report(span, message);
            }
        }
    }
}

/// The width of a token in UTF-16 units, as abaplint counts columns.
fn js(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

declare_rule!(SpaceBeforeDot);
