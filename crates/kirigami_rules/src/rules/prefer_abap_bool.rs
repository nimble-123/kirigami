//! `prefer_abap_bool`: `abap_bool` instead of other boolean types.

use crate::util::{concat_node, has_syntax_errors, node_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_abap_bool",
    title: "Prefer abap_bool",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports declarations typed with `xfeld`, `sap_bool`, `boole_d` or `flag`; \
                  use `abap_bool`. The fix replaces the type.",
    bad_example: "DATA is_valid TYPE xfeld.",
    good_example: "DATA is_valid TYPE abap_bool.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferAbapBool {}

const FORBIDDEN: &[&str] = &["XFELD", "SAP_BOOL", "BOOLE_D", "FLAG"];

impl Rule for PreferAbapBool {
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
        for stmt in file.statements() {
            if !matches!(
                stmt.kind(),
                K::DataStmt | K::ClassDataStmt | K::ConstantsStmt | K::TypesStmt | K::FieldSymbolStmt
            ) {
                continue;
            }
            let Some(name) = stmt.syntax().descendants().find(|n| n.kind() == K::TypeName) else {
                continue;
            };
            let upper = concat_node(&name).to_ascii_uppercase();
            if !FORBIDDEN.contains(&upper.as_str()) {
                continue;
            }
            let span = node_span(&name);
            cx.report_with_fix(
                span,
                format!("Use abap_bool instead of {upper}"),
                Fix::safe("Use abap_bool", vec![TextEdit::replace(span, "abap_bool")]),
            );
        }
    }
}

declare_rule!(PreferAbapBool);
