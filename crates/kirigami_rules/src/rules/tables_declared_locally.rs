//! `tables_declared_locally`: Check for locally declared TABLES.

use crate::util::{has_syntax_errors, outermost, statement_span};
use kirigami_parser::abap::ast::Statement;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "tables_declared_locally",
    title: "Check for locally declared TABLES",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "`TABLES` declarations are always global, so they belong at the top of the program, not in a form or function module.",
    bad_example: "FORM foo.\n  TABLES t100.\nENDFORM.",
    good_example: "TABLES t000.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TablesDeclaredLocally {}

impl Rule for TablesDeclaredLocally {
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
        let mut out = Vec::new();
        for kind in [K::FormBlock, K::FunctionBlock] {
            for block in outermost(file.syntax(), kind) {
                let tables = block.descendants().find(|n| n.kind() == K::TablesStmt);
                if let Some(stmt) = tables.and_then(Statement::cast) {
                    out.push(statement_span(&stmt));
                }
            }
        }
        out.sort_by_key(|s| s.start);
        for span in out {
            cx.report(span, "Declare TABLES globaly");
        }
    }
}

declare_rule!(TablesDeclaredLocally);
