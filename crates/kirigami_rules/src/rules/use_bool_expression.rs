//! `use_bool_expression`: `xsdbool( )` instead of an `IF` that sets
//! `abap_true` or `abap_false`.

use crate::util::{concat_node, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "use_bool_expression",
    title: "Use boolean expression",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `IF … ELSE … ENDIF` that only sets one variable to `abap_true` or \
                  `abap_false`, and `COND` that returns them; use `xsdbool( )`. The fix \
                  rewrites the `IF`.",
    bad_example: "IF line IS INITIAL.\n  has_entries = abap_false.\nELSE.\n  has_entries = abap_true.\nENDIF.",
    good_example: "has_entries = xsdbool( line IS NOT INITIAL ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UseBoolExpression {}

fn text_of(e: &SyntaxElement) -> String {
    match e {
        rowan::NodeOrToken::Node(n) => concat_node(n),
        rowan::NodeOrToken::Token(t) => t.text().to_string(),
    }
}

/// The only statement of a body (no comments either), if it is an
/// assignment: its target and source.
fn single_assignment(body: Option<SyntaxNode>) -> Option<(String, String)> {
    let body = body?;
    let statements: Vec<Statement> = body.descendants().filter_map(Statement::cast).collect();
    if statements.len() != 1 {
        return None;
    }
    let stmt = &statements[0];
    if stmt.kind() != K::AssignmentStmt {
        return None;
    }
    let parts: Vec<SyntaxElement> = stmt
        .syntax()
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia() && e.kind() != K::Period)
        .collect();
    let [target, op, source] = parts.as_slice() else { return None };
    if op.as_token().is_none_or(|t| t.text() != "=") {
        return None;
    }
    Some((text_of(target), text_of(source).to_ascii_uppercase()))
}

impl Rule for UseBoolExpression {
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
        for block in file.syntax().descendants().filter(|n| n.kind() == K::IfBlock) {
            if block.ancestors().skip(1).any(|a| a.kind() == K::IfBlock)
                || block.children().any(|n| n.kind() == K::ElseIfClause)
            {
                continue;
            }
            let Some((mut target, body_source)) =
                single_assignment(block.children().find(|n| n.kind() == K::Body))
            else {
                continue;
            };
            let else_body = block
                .children()
                .find(|n| n.kind() == K::ElseClause)
                .and_then(|e| e.children().find(|n| n.kind() == K::Body));
            let Some((else_target, else_source)) = single_assignment(else_body) else {
                continue;
            };
            // the fix keeps an inline declaration, unlike abaplint's
            let declared = target.clone();
            if target.len() > 6 && target[..5].eq_ignore_ascii_case("DATA(") {
                target = target[5..target.len() - 1].to_string();
            }
            if !target.eq_ignore_ascii_case(&else_target) {
                continue;
            }
            let negate = match (body_source.as_str(), else_source.as_str()) {
                ("ABAP_TRUE", "ABAP_FALSE") => false,
                ("ABAP_FALSE", "ABAP_TRUE") => true,
                _ => continue,
            };
            let Some(if_stmt) = block.children().find_map(Statement::cast) else { continue };
            let Some(cond) = if_stmt.syntax().children().next() else { continue };
            let Some(endif) = block.children().filter_map(Statement::cast).last() else { continue };
            let span = Span::new(statement_span(&if_stmt).start, statement_span(&endif).end);
            let cond = concat_node(&cond);
            let replacement = if negate {
                format!("{declared} = xsdbool( NOT ( {cond} ) ).")
            } else {
                format!("{declared} = xsdbool( {cond} ).")
            };
            let message = if negate {
                "Use xsdbool instead of IF, negate expression"
            } else {
                "Use xsdbool instead of IF"
            };
            if block.descendants_with_tokens().any(|e| e.kind().is_comment()) {
                // comments would get lost
                cx.report(span, message);
            } else {
                let fix = Fix::safe("Use xsdbool", vec![TextEdit::replace(span, replacement)]);
                cx.report_with_fix(span, message, fix);
            }
        }
        for ctor in file.syntax().descendants().filter(|n| n.kind() == K::ConstructorExpr) {
            if !is_cond(ctor.clone()) || ctor.ancestors().skip(1).any(is_cond) {
                continue;
            }
            // the body: from the first token after "(" to the last before ")"
            let tokens = crate::util::node_tokens(&ctor);
            let Some(open) = tokens.iter().position(|t| t.kind() == K::LParen) else { continue };
            let body = &tokens[open + 1..tokens.len().saturating_sub(1)];
            if body.is_empty() {
                continue;
            }
            let concat = crate::util::join_tokens(body).to_ascii_uppercase();
            if concat.ends_with(" THEN ABAP_TRUE ELSE ABAP_FALSE")
                || concat.ends_with(" THEN ABAP_TRUE")
                || concat.ends_with(" THEN ABAP_FALSE ELSE ABAP_TRUE")
            {
                let start = crate::util::token_span(&body[0]).start;
                let end = crate::util::token_span(&body[body.len() - 1]).end;
                cx.report(Span::new(start, end), "Use xsdbool");
            }
        }
    }
}

fn is_cond(n: SyntaxNode) -> bool {
    n.kind() == K::ConstructorExpr
        && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("COND"))
}

declare_rule!(UseBoolExpression);
