//! `identical_move`: assignments of a value to itself.

use crate::util::{concat_node, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "identical_move",
    title: "Identical move",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports assignments whose source is the target: `lv_value = lv_value.`",
    bad_example: "DATA lv_value TYPE i.\nlv_value = lv_value.",
    good_example: "DATA lv_value TYPE i.\nlv_value = 5.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IdenticalMove {}

impl Rule for IdenticalMove {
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
        for stmt in file.syntax().descendants().filter(|n| n.kind().is_statement()).filter_map(Statement::cast) {
            let nodes: Vec<_> = stmt.syntax().children().collect();
            let (target, source) = match stmt.kind() {
                // the first target and the source
                K::AssignmentStmt => (nodes.first(), nodes.last()),
                K::MoveStmt => (nodes.last(), nodes.first()),
                _ => continue,
            };
            let (Some(target), Some(source)) = (target, source) else { continue };
            if nodes.len() < 2 {
                continue;
            }
            let (target, source) = (concat_node(target).to_ascii_uppercase(), concat_node(source).to_ascii_uppercase());
            if source == target {
                out.push((statement_span(&stmt), format!("Identical MOVE from \"{source}\" to \"{target}\"")));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(IdenticalMove);
