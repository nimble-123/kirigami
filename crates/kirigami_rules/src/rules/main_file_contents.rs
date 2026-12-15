//! `main_file_contents`: programs begin with `REPORT` or `PROGRAM`, type
//! pools with `TYPE-POOL`, with the name of the object.

use crate::util::{first_token_span, has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "main_file_contents",
    title: "Main file contents",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Programs (not includes, not module pools) must begin with `REPORT <name>.` \
                  or `PROGRAM <name>.`, type pools with `TYPE-POOL <name>.`; the name is \
                  that of the object. Not checked for ABAP Cloud.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MainFileContents {}

impl Rule for MainFileContents {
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
        if cx.settings.cloud || has_syntax_errors(cx) {
            return;
        }
        let Some(name) = cx.file.name.filter(|n| n.is_main()) else { return };
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let (expected, what) = match name.object_type.as_str() {
            "PROG" => {
                let skip = registry
                    .files_of(object)
                    .any(|(_, i)| i.program_include || i.module_pool);
                if skip {
                    return;
                }
                ([K::ReportStmt, K::ProgramStmt].as_slice(), "PROG")
            }
            "TYPE" => ([K::TypePoolStmt].as_slice(), "TYPE"),
            _ => return,
        };
        let first = file.statements().next();
        let start = Span::empty(0);
        let msg = |d: &str| format!("Main file must have specific contents: {d}");
        let Some(first) = first.filter(|s| expected.contains(&s.kind())) else {
            let d = if what == "PROG" {
                "Report must begin with REPORT or PROGRAM"
            } else {
                "Type pool must begin with TYPE-POOL"
            };
            cx.report(start, msg(d));
            return;
        };
        let report_name = first
            .syntax()
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == K::Ident);
        match report_name {
            None if what == "PROG" => cx.report(
                first_token_span(&first),
                msg("Add report name to REPORT or PROGRAM statement"),
            ),
            Some(n) if !n.text().eq_ignore_ascii_case(&name.object_name) => {
                let d = if what == "PROG" {
                    "REPORT or PROGRAM name must match filename"
                } else {
                    "TYPE-POOL name must match filename"
                };
                cx.report(token_span(&n), msg(d));
            }
            _ => {}
        }
    }
}

declare_rule!(MainFileContents);
