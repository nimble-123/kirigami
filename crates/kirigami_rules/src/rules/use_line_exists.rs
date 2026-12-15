//! `use_line_exists`: `line_exists( )` instead of `READ TABLE …
//! TRANSPORTING NO FIELDS` and a check of `sy-subrc`.

use crate::util::{concat_node, concat_tokens, join_tokens, node_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "use_line_exists",
    title: "Use line_exists",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `READ TABLE … TRANSPORTING NO FIELDS` without `BINARY SEARCH` \
                  whose next statement checks `sy-subrc` and where none of the next four \
                  uses `sy-tabix`; write `line_exists( )` instead.",
    bad_example: "READ TABLE my_table TRANSPORTING NO FIELDS WITH KEY key = 'A'.\nIF sy-subrc = 0.\n  run_further( ).\nENDIF.",
    good_example: "IF line_exists( my_table[ key = 'A' ] ).\n  run_further( ).\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UseLineExists {}

/// Whether an outermost condition of the statement compares `sy-subrc`
/// directly, as abaplint's search for `Source` in `Cond` sees it.
fn checks_subrc(stmt: &Statement) -> bool {
    let mut walk = stmt.syntax().preorder();
    while let Some(event) = walk.next() {
        let rowan::WalkEvent::Enter(n) = event else { continue };
        if is_cond(&n) {
            walk.skip_subtree();
            if compares_subrc(&n) {
                return true;
            }
        }
    }
    false
}

/// `boolc( sy-subrc = 0 )` parses like a named argument.
fn is_pseudo_comparison(n: &SyntaxNode) -> bool {
    n.kind() == K::NamedArg
        && n.parent()
            .and_then(|args| args.parent())
            .and_then(|call| call.first_token())
            .is_some_and(|t| ["boolc", "xsdbool", "boolx"].iter().any(|f| t.text().eq_ignore_ascii_case(f)))
}

fn is_cond(n: &SyntaxNode) -> bool {
    matches!(n.kind(), K::ComparisonExpr | K::LogicalExpr | K::NotExpr) || is_pseudo_comparison(n)
}

fn compares_subrc(n: &SyntaxNode) -> bool {
    match n.kind() {
        K::LogicalExpr | K::NotExpr | K::ParenExpr => n.children().any(|c| compares_subrc(&c)),
        K::ComparisonExpr => n.children().any(|o| concat_node(&o).eq_ignore_ascii_case("sy-subrc")),
        K::NamedArg if is_pseudo_comparison(n) => {
            let tokens = node_tokens(n);
            let name: Vec<_> = tokens.iter().take_while(|t| t.text() != "=").cloned().collect();
            join_tokens(&name).eq_ignore_ascii_case("sy-subrc")
        }
        _ => false,
    }
}

impl Rule for UseLineExists {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let statements: Vec<Statement> = file.statements().collect();
        for (i, stmt) in statements.iter().enumerate() {
            if stmt.kind() != K::ReadTableStmt {
                continue;
            }
            let concat = concat_tokens(stmt).to_ascii_uppercase();
            if !concat.contains(" TRANSPORTING NO FIELDS") || concat.contains(" BINARY SEARCH") {
                continue;
            }
            if !statements.get(i + 1).is_some_and(checks_subrc) {
                continue;
            }
            let tabix = statements
                .iter()
                .skip(i + 1)
                .take(4)
                .any(|s| concat_tokens(s).to_ascii_uppercase().contains(" SY-TABIX"));
            if !tabix {
                cx.report(statement_span(stmt), "Use line_exists");
            }
        }
    }
}

declare_rule!(UseLineExists);
