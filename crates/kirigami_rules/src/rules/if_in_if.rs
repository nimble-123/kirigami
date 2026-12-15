//! `if_in_if`: an `IF` whose only content is another `IF`, and an `ELSE`
//! whose only content is an `IF`.

use crate::util::{outermost, delete_statement, first_token_span, has_syntax_errors, node_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, Block, Clause, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "if_in_if",
    title: "IF in IF",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports an `IF` without `ELSE` whose only content is an `IF` without `ELSE` \
                  (join the conditions with `AND`), and an `ELSE` whose only content is an \
                  `IF` (use `ELSEIF`; the fix does that, once per file and run).",
    bad_example: "IF condition1.\n  IF condition2.\n    ...\n  ENDIF.\nENDIF.",
    good_example: "IF ( condition1 ) AND ( condition2 ).\n  ...\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IfInIf {}

/// The only block in a body, if the body holds nothing else.
fn only_if(body: Option<SyntaxNode>) -> Option<Block> {
    let body = body?;
    let mut items = body.children().filter(|n| n.kind() != K::EmptyStmt);
    let first = items.next()?;
    if items.next().is_some() || first.kind() != K::IfBlock {
        return None;
    }
    Block::cast(first)
}

fn has_else(block: &Block) -> bool {
    block
        .clauses()
        .any(|c| matches!(c.kind(), K::ElseClause | K::ElseIfClause))
}

impl Rule for IfInIf {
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
        if has_syntax_errors(cx)
            || cx.file.name.is_some_and(|n| n.object_type == "INTF")
        {
            return;
        }
        let ifs: Vec<Block> = outermost(file.syntax(), K::IfBlock)
            .into_iter()
            .filter_map(Block::cast)
            .collect();
        for block in &ifs {
            if has_else(block) {
                continue;
            }
            let Some(nested) = only_if(block.body()) else { continue };
            if has_else(&nested) {
                continue;
            }
            if let Some(opener) = block.opener() {
                cx.report(first_token_span(&opener), "IF in IF. Use IF cond1 AND cond2 instead");
            }
        }
        let mut fixed = false;
        for clause in outermost(file.syntax(), K::ElseClause)
            .into_iter()
            .filter_map(Clause::cast)
        {
            {
                let Some(nested) = only_if(clause.body()) else { continue };
                let Some(els) = clause.opener() else { continue };
                let at = first_token_span(&els);
                let fix = (!fixed)
                    .then(|| {
                        let period = els.period()?;
                        let iff = nested.opener()?;
                        let endif = nested.closer()?;
                        let start = first_token_span(&iff).start;
                        Some(Fix::safe(
                            "Change ELSE part to ELSEIF",
                            vec![
                                TextEdit::delete(Span::new(
                                    node_span_of_token(&period).start,
                                    start,
                                )),
                                delete_statement(cx.text(), node_span(endif.syntax())),
                            ],
                        ))
                    })
                    .flatten();
                match fix {
                    Some(fix) => {
                        fixed = true;
                        cx.report_with_fix(at, "Change ELSE part to ELSEIF", fix);
                    }
                    None => cx.report(at, "Change ELSE part to ELSEIF"),
                }
            }
        }
    }
}

fn node_span_of_token(t: &kirigami_parser::abap::SyntaxToken) -> Span {
    crate::util::token_span(t)
}

declare_rule!(IfInIf);
