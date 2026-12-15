//! `reduce_procedural_code`: FORMs and function modules with many
//! statements.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "reduce_procedural_code",
    title: "Reduce procedural code",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports FORMs and function modules with `max_statements` statements or \
                  more; delegate the logic to a class method. Comments do not count.",
    bad_example: "FORM foo.\n  DATA lv_bar TYPE i.\n  lv_bar = 2 + 2.\n  \" … ten more statements\nENDFORM.",
    good_example: "FORM foo.\n  NEW zcl_global_class( )->run_logic( ).\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "max_statements",
        description: "From this many statements on a FORM or function module is reported (default 10).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReduceProceduralCode {
    pub max_statements: i64,
}

impl Default for ReduceProceduralCode {
    fn default() -> ReduceProceduralCode {
        ReduceProceduralCode { max_statements: 10 }
    }
}

impl Rule for ReduceProceduralCode {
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
        let mut open: Option<Statement> = None;
        let mut count: i64 = 0;
        for stmt in file.statements() {
            match stmt.kind() {
                K::FormStmt | K::FunctionStmt => {
                    open = Some(stmt);
                    count = 0;
                }
                K::EndFormStmt | K::EndFunctionStmt => {
                    if let Some(start) = open.take()
                        && count >= self.max_statements
                    {
                        cx.report(
                            statement_span(&start),
                            format!("Reduce procedural code, max {} statements", self.max_statements),
                        );
                    }
                }
                _ if open.is_some() => count += 1,
                _ => {}
            }
        }
    }
}

declare_rule!(ReduceProceduralCode);
