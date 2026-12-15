//! `superfluous_value`: `VALUE #( … )` around a single operand of an
//! inline declaration.

use crate::util::{has_syntax_errors, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "superfluous_value",
    title: "Superfluous VALUE",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `VALUE #( … )` with a simple body as the source of an inline \
                  declaration: the left-hand side is inline, so the type comes from the body \
                  anyway.",
    bad_example: "DATA(message_entry) = VALUE #( message_table[ msgno = msgno ] ).",
    good_example: "DATA(message_entry) = message_table[ msgno = msgno ].",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuperfluousValue {}

impl Rule for SuperfluousValue {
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
        if has_syntax_errors(cx) {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.statements() {
            if stmt.kind() != K::AssignmentStmt {
                continue;
            }
            let parts: Vec<_> = stmt
                .syntax()
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia() && !matches!(e.kind(), K::Period | K::Pragma))
                .collect();
            let [target, op, source] = parts.as_slice() else { continue };
            let inline_data = target.as_node().is_some_and(|n| {
                n.kind() == K::InlineDecl && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("DATA") || t.text().eq_ignore_ascii_case("FINAL"))
            });
            if !inline_data || op.as_token().is_none_or(|t| t.text() != "=") {
                continue;
            }
            let Some(source) = source.as_node().filter(|n| n.kind() == K::ConstructorExpr) else {
                continue;
            };
            let items: Vec<_> = source
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .collect();
            let value = items
                .first()
                .and_then(|e| e.as_token())
                .is_some_and(|t| t.text().eq_ignore_ascii_case("VALUE"));
            let infer = items
                .get(1)
                .and_then(|e| e.as_node())
                .is_some_and(|n| n.kind() == K::TypeName && n.text() == "#");
            // VALUE, the type, the parentheses and one item between them
            let simple = items.len() == 5
                && items[2].kind() == K::LParen
                && items[4].kind() == K::RParen;
            if value && infer && simple {
                out.push(statement_span(&stmt));
            }
        }
        for span in out {
            cx.report(span, "Superfluous VALUE expression");
        }
    }
}

declare_rule!(SuperfluousValue);
