//! `no_inline_in_optional_branches`: inline declarations inside IF,
//! CASE and loops.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_inline_in_optional_branches",
    title: "Don't declare inline in optional branches",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the first inline declaration inside each IF, CASE, LOOP, WHILE, DO \
                  and SELECT loop, including nested ones; TRY is not an optional branch.",
    bad_example: "IF condition = abap_true.\n  DATA(value) = 1.\nENDIF.",
    good_example: "DATA value TYPE i.\nIF condition = abap_true.\n  value = 1.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoInlineInOptionalBranches {}

impl Rule for NoInlineInOptionalBranches {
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
        let candidates = file.syntax().descendants().filter(|n| match n.kind() {
            K::IfBlock | K::CaseBlock | K::DoBlock | K::WhileBlock | K::SelectBlock => true,
            // not LOOP AT SCREEN
            K::LoopBlock => first_statement_kind(n) == Some(K::LoopStmt),
            _ => false,
        });
        for block in candidates {
            // abaplint's findAllStructures does not look inside a match
            let head = first_statement_kind(&block);
            if block
                .ancestors()
                .skip(1)
                .any(|a| a.kind() == block.kind() && first_statement_kind(&a) == head)
            {
                continue;
            }
            // DATA( ) and FINAL( ), not FIELD-SYMBOL( )
            let inline = block.descendants().filter(|n| n.kind() == K::InlineDecl).find_map(|n| {
                n.first_token().filter(|t| !t.text().eq_ignore_ascii_case("FIELD-SYMBOL"))
            });
            // nested blocks report the same declaration again, like abaplint
            if let Some(keyword) = inline {
                cx.report(token_span(&keyword), "Don't declare inline in optional branches");
            }
        }
    }
}

fn first_statement_kind(n: &kirigami_parser::abap::SyntaxNode) -> Option<K> {
    n.children().find_map(Statement::cast).map(|s| s.kind())
}

declare_rule!(NoInlineInOptionalBranches);
