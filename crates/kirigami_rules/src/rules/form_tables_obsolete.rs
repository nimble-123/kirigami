//! `form_tables_obsolete`: `TABLES` parameters of forms.

use crate::util::{direct_keyword, has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "form_tables_obsolete",
    title: "TABLES parameters are obsolete",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `TABLES` parameters of forms.",
    bad_example: "FORM update_items TABLES items.\nENDFORM.",
    good_example: "FORM update_items CHANGING items TYPE ty_items.\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FormTablesObsolete {}

impl Rule for FormTablesObsolete {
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
        if has_syntax_errors(cx) || cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            return;
        }
        for stmt in file
            .statements()
            .filter(|s| matches!(s.kind(), K::FormStmt | K::FormDefinitionStmt))
        {
            if let Some(t) = direct_keyword(stmt.syntax(), "TABLES") {
                cx.report(token_span(&t), "FORM TABLES parameters are obsolete");
            }
        }
    }
}

declare_rule!(FormTablesObsolete);
