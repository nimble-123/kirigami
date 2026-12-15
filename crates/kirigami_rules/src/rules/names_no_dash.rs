//! `names_no_dash`: no dashes in the names of forms, data, parameters
//! and select-options.

use crate::naming;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "names_no_dash",
    title: "No dashes in FORM and DATA names",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks for a \"-\" in FORM, DATA, PARAMETER and SELECT-OPTION names.",
    bad_example: "DATA foo-bar TYPE i.",
    good_example: "DATA foobar TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MESSAGE: &str = "No dash allowed in FORM and DATA names";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NamesNoDash {}

/// The first name token directly in `node`.
fn name_token(node: &kirigami_parser::abap::SyntaxNode) -> Option<SyntaxToken> {
    node.children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Ident)
}

impl Rule for NamesNoDash {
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
        let programs = !cx.file.name.is_some_and(|n| matches!(n.object_type.as_str(), "CLAS" | "INTF"));
        for node in file.syntax().descendants() {
            let token = match node.kind() {
                K::FormStmt | K::ParametersStmt | K::SelectOptionsStmt if programs => {
                    let Some(t) = name_token(&node) else { continue };
                    // abaplint reports at the dash
                    if let Some(i) = t.text().find('-') {
                        let at = u32::from(t.text_range().start()) + i as u32;
                        cx.report(Span::new(at, at + 1), MESSAGE);
                    }
                    continue;
                }
                K::DataStmt | K::ClassDataStmt | K::ConstantsStmt | K::StaticsStmt => {
                    naming::declaration(&node).map(|(_, t)| t)
                }
                K::RangesStmt => name_token(&node),
                _ => continue,
            };
            if let Some(t) = token.filter(|t| t.text().contains('-')) {
                let start = u32::from(t.text_range().start());
                let len = t.text().find('-').unwrap_or(t.text().len()) as u32;
                cx.report(Span::new(start, start + len), MESSAGE);
            }
        }
    }
}

declare_rule!(NamesNoDash);
