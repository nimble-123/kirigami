//! `catch_and_raise`: `CATCH` blocks that only raise the caught exception.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "catch_and_raise",
    title: "Catch and re-raise same exception",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CATCH … INTO x` blocks whose only statement is `RAISE EXCEPTION \
                  x`: the block has no effect.",
    bad_example: "TRY.\n  something( ).\nCATCH zcx_something INTO DATA(lv_exc).\n  RAISE EXCEPTION lv_exc.\nENDTRY.",
    good_example: "TRY.\n  something( ).\nCATCH zcx_something.\n  \" handle exception\nENDTRY.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CatchAndRaise {}

/// The variable after `INTO`, upper case: `LV_EXC` in `INTO DATA(lv_exc)`.
fn caught(catch: &Statement) -> Option<String> {
    let tokens = catch.tokens();
    let into = tokens.iter().position(|t| t.text().eq_ignore_ascii_case("INTO"))?;
    let rest = &tokens[into + 1..];
    let first = rest.first()?;
    let name = if first.parent().is_some_and(|p| p.kind() == K::InlineDecl) {
        rest.iter().find(|t| t.kind() == K::Ident)?
    } else {
        first
    };
    Some(name.text().to_ascii_uppercase())
}

impl Rule for CatchAndRaise {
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
        for clause in file.syntax().descendants().filter(|n| n.kind() == K::CatchClause) {
            let statements: Vec<Statement> = clause
                .descendants()
                .filter(|n| n.kind().is_statement())
                .filter_map(Statement::cast)
                .collect();
            let [catch, raise] = statements.as_slice() else { continue };
            if catch.kind() != K::CatchStmt || raise.kind() != K::RaiseExceptionStmt {
                continue;
            }
            let Some(var) = caught(catch) else { continue };
            let words: Vec<String> = raise.tokens().iter().map(|t| t.text().to_ascii_uppercase()).collect();
            if let [r, e, x] = words.as_slice()
                && r == "RAISE"
                && e == "EXCEPTION"
                && *x == var
            {
                out.push(statement_span(catch));
            }
        }
        for span in out {
            cx.report(span, "Caught exception is immediately re-raised, CATCH block has no effect");
        }
    }
}

declare_rule!(CatchAndRaise);
