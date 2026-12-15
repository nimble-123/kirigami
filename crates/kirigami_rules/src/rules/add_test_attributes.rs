//! `add_test_attributes`: test classes without `DURATION` or `RISK LEVEL`.

use crate::util::{concat_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "add_test_attributes",
    title: "Add test attributes for tests classes with test methods",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports test classes with test methods whose definition has no `DURATION` \
                  or no `RISK LEVEL`.",
    bad_example: "CLASS ltcl_test1 DEFINITION FINAL FOR TESTING.\n  PRIVATE SECTION.\n    METHODS test FOR TESTING RAISING cx_static_check.\nENDCLASS.",
    good_example: "CLASS ltcl_test2 DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.\n  PRIVATE SECTION.\n    METHODS test FOR TESTING RAISING cx_static_check.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AddTestAttributes {}

/// abaplint's `concatTokens`, upper case and with the period.
fn concat(stmt: &Statement) -> String {
    format!("{}.", concat_tokens(stmt).to_ascii_uppercase())
}

impl Rule for AddTestAttributes {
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
        for block in file.syntax().descendants().filter(|n| n.kind() == K::ClassDefinitionBlock) {
            let Some(cdef) = block
                .descendants()
                .find(|n| n.kind() == K::ClassDefinitionStmt)
                .and_then(Statement::cast)
            else {
                continue;
            };
            let text = concat(&cdef);
            if !text.contains(" FOR TESTING") {
                continue;
            }
            let duration = text.contains(" DURATION ");
            let risk_level = text.contains(" RISK LEVEL ");
            if duration && risk_level {
                continue;
            }
            let test_method = block
                .descendants()
                .filter(|n| matches!(n.kind(), K::MethodsStmt | K::ClassMethodsStmt))
                .filter_map(Statement::cast)
                .any(|m| concat(&m).contains(" FOR TESTING"));
            if !test_method {
                continue;
            }
            let span = statement_span(&cdef);
            if !duration {
                out.push((span, "Add DURATION"));
            }
            if !risk_level {
                out.push((span, "Add RISK LEVEL"));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(AddTestAttributes);
