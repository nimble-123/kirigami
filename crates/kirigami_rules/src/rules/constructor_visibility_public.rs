//! `constructor_visibility_public`: the instance constructor of a global
//! class outside the public section.

use crate::util::node_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Clause, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "constructor_visibility_public",
    title: "Check constructor visibility is public",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the method `constructor` of a global class outside the public \
                  section, also if the class is not `CREATE PUBLIC`.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC CREATE PRIVATE.\n  PRIVATE SECTION.\n    METHODS constructor.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC CREATE PRIVATE.\n  PUBLIC SECTION.\n    METHODS constructor.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConstructorVisibilityPublic {}

impl Rule for ConstructorVisibilityPublic {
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
        let Some(name) = cx.file.name.filter(|n| n.object_type == "CLAS" && n.is_main()) else {
            return;
        };
        let global = file
            .blocks()
            .filter(|b| b.kind() == K::ClassDefinitionBlock)
            .find(|b| b.name().is_some_and(|n| n.eq_ignore_ascii_case(&name.object_name)));
        let Some(global) = global else { return };
        for clause in global.clauses().filter(|c| c.kind() == K::SectionClause) {
            let public = clause.opener().is_some_and(|o| o.kind() == K::PublicSectionStmt);
            if public {
                continue;
            }
            for method in methods(&clause) {
                let Some(n) = method.syntax().children().find(|n| n.kind() == K::Name) else {
                    continue;
                };
                if n.text().to_string().trim().eq_ignore_ascii_case("constructor") {
                    cx.report(node_span(&n), "Constructor visibility should be public");
                }
            }
        }
    }
}

fn methods(clause: &Clause) -> Vec<Statement> {
    clause
        .body_statements()
        .into_iter()
        .filter(|s| s.kind() == K::MethodsStmt)
        .collect()
}


declare_rule!(ConstructorVisibilityPublic);
