//! `no_aliases`: `ALIASES` in classes and interfaces.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_aliases",
    title: "No ALIASES",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `ALIASES` in class and interface definitions.",
    bad_example: "ALIASES foo FOR bar.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "ignore_private",
        description: "Skip aliases in the private section of a class.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoAliases {
    pub ignore_private: bool,
}

impl Rule for NoAliases {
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
        for stmt in file.statements().filter(|s| s.kind() == K::AliasesStmt) {
            let in_class = stmt.syntax().ancestors().find_map(|a| match a.kind() {
                K::ClassDefinitionBlock => Some(true),
                K::InterfaceBlock => Some(false),
                _ => None,
            });
            let Some(in_class) = in_class else { continue };
            if in_class && self.ignore_private && section(&stmt) == Some(K::PrivateSectionStmt) {
                continue;
            }
            if let Some(name) = stmt.tokens().into_iter().find(|t| t.kind() == K::Ident) {
                out.push(token_span(&name));
            }
        }
        for span in out {
            cx.report(span, "Do not use ALIASES");
        }
    }
}

/// The section statement the statement belongs to.
fn section(stmt: &Statement) -> Option<K> {
    let section_of = |n: &kirigami_parser::abap::SyntaxNode| {
        n.children().find(|c| {
            matches!(c.kind(), K::PublicSectionStmt | K::ProtectedSectionStmt | K::PrivateSectionStmt)
        })
    };
    if let Some(clause) = stmt.syntax().ancestors().find(|a| a.kind() == K::SectionClause) {
        return section_of(&clause).map(|s| s.kind());
    }
    // sections as siblings: the last section statement before the statement
    let mut node = stmt.syntax().clone();
    if let Some(chain) = stmt.chain() {
        node = chain.syntax().clone();
    }
    node.siblings(rowan::Direction::Prev)
        .find(|n| matches!(n.kind(), K::PublicSectionStmt | K::ProtectedSectionStmt | K::PrivateSectionStmt))
        .map(|n| n.kind())
}

declare_rule!(NoAliases);
