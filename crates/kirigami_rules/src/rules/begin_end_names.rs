//! `begin_end_names`: `BEGIN OF` and `END OF` name the same structure, and
//! something stands between them.

use crate::util::{direct_keyword, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxToken;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "begin_end_names",
    title: "Check BEGIN END names",
    group: Group::Syntax,
    tags: &[Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Error,
    description: "Checks that the names of BEGIN OF and END OF match, and that there are \
                  statements between BEGIN and END. Covers DATA, CLASS-DATA, CONSTANTS, \
                  STATICS, TYPES and TYPES … ENUM. Files with syntax errors are skipped.",
    bad_example: "DATA: BEGIN OF stru,\n        field TYPE i,\n      END OF structure_not_the_same.",
    good_example: "DATA: BEGIN OF stru,\n        field TYPE i,\n      END OF stru.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BeginEndNames {}

struct Open {
    kind: K,
    name: SyntaxToken,
    children: usize,
}

impl Rule for BeginEndNames {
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
        let has_errors = match cx.file.source {
            crate::Source::Abap(parse) => !parse.errors().is_empty(),
            _ => true,
        };
        if has_errors {
            return;
        }
        let mut stack: Vec<Open> = Vec::new();
        for stmt in file.statements() {
            let kind = stmt.kind();
            let decl = matches!(
                kind,
                K::DataStmt | K::ClassDataStmt | K::ConstantsStmt | K::StaticsStmt | K::TypesStmt
            )
            .then(|| stmt.syntax().children().find_map(Declaration::cast))
            .flatten()
            .filter(|d| {
                !["COMMON", "MESH"]
                    .iter()
                    .any(|w| direct_keyword(d.syntax(), w).is_some())
            });
            let begin = decl.as_ref().filter(|d| d.is_begin());
            let end = decl.as_ref().filter(|d| d.is_end());
            if let Some(end) = end {
                let Some(open) = stack.pop() else { continue };
                let Some(last) = end.name() else { continue };
                if open.kind != kind {
                    continue;
                }
                if !open.name.text().eq_ignore_ascii_case(last.text()) {
                    let fix = Fix::safe(
                        format!("Rename to {}", open.name.text()),
                        vec![TextEdit::replace(token_span(&last), open.name.text())],
                    );
                    cx.report_with_fix(token_span(&open.name), "BEGIN END names must match", fix);
                }
                if open.children == 0 {
                    cx.report(
                        token_span(&open.name),
                        "There must be statements between BEGIN and END",
                    );
                }
                continue;
            }
            if let Some(top) = stack.last_mut() {
                top.children += 1;
            }
            if let Some(name) = begin.and_then(Declaration::name) {
                stack.push(Open {
                    kind,
                    name,
                    children: 0,
                });
            }
        }
    }
}

declare_rule!(BeginEndNames);
