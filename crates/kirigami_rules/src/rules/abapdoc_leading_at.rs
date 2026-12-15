//! `abapdoc_leading_at`: ABAP Doc lines starting with `@` but no command.

use crate::util::{StreamItem, statement_stream, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_leading_at",
    title: "ABAP Doc line starting with @",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports ABAP Doc lines that start with `@` not followed by one of the \
                  commands `@parameter`, `@raising` and `@exception`, like a CDS annotation; \
                  the system warns that a command was expected. An `@` in the middle of a line \
                  is plain text. Checks ABAP Doc inside class definitions and interfaces.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! the first of\n    \"! @UI.presentationVariant sortOrder\n    DATA mv_sort_field TYPE string.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    \"! the first of @UI.presentationVariant\n    \"! sortOrder\n    DATA mv_sort_field TYPE string.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

static COMMAND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^@(parameter|raising|exception)(\s|$)").expect("valid"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocLeadingAt {}

impl Rule for AbapdocLeadingAt {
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
        let mut definition = false;
        for item in statement_stream(file.syntax()) {
            match item {
                StreamItem::Statement(n) if matches!(n.kind(), K::ClassDefinitionStmt | K::InterfaceStmt) => {
                    definition = true;
                }
                StreamItem::Statement(n) if matches!(n.kind(), K::EndClassStmt | K::EndInterfaceStmt) => {
                    definition = false;
                }
                StreamItem::Comment(t) if definition && t.text().starts_with("\"!") => {
                    let text = t.text()[2..].trim_start();
                    if text.starts_with('@') && !COMMAND.is_match(text) {
                        out.push(token_span(&t));
                    }
                }
                _ => {}
            }
        }
        for span in out {
            cx.report(
                span,
                "A command was expected after ABAP Doc symbol \"@\", move the \"@\" away from the start of the line",
            );
        }
    }
}

declare_rule!(AbapdocLeadingAt);
