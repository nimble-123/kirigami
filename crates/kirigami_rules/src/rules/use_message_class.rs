//! `use_message_class`: `MESSAGE` with an inline text or a variable
//! instead of a message class.

use crate::util::{statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "use_message_class",
    title: "Use message class",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports `MESSAGE` with an inline text or a variable instead of a message of a \
                  message class (SE91). With `allow_exceptions`, `MESSAGE` with an object \
                  reference (`MESSAGE lx_error TYPE 'E'`) is allowed; of types outside the \
                  project only those with `CX_` in their name count as object references.",
    bad_example: "MESSAGE 'Something went wrong' TYPE 'E'.",
    good_example: "MESSAGE e001(bc_msg).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_exceptions",
        description: "Allow `MESSAGE` with an object reference (default true).",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UseMessageClass {
    pub allow_exceptions: bool,
}

impl Default for UseMessageClass {
    fn default() -> Self {
        UseMessageClass {
            allow_exceptions: true,
        }
    }
}

impl Rule for UseMessageClass {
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
        let mut found = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind() == K::MessageStmt) {
            let Some(spec) = stmt.children().find(|n| n.kind() == K::MessageSpec) else {
                continue;
            };
            let Some(first) = spec.children_with_tokens().find(|e| !e.kind().is_trivia()) else {
                continue;
            };
            let source = match first {
                NodeOrToken::Node(n) => n,
                NodeOrToken::Token(_) => continue,
            };
            found.push((stmt.clone(), source));
        }
        if found.is_empty() {
            return;
        }
        let allow = self.allow_exceptions;
        let reports = with_file_typer(cx, file, |ft| {
            found
                .into_iter()
                .filter(|(_, source)| {
                    if !allow || source.kind() != K::PathExpr {
                        return true;
                    }
                    // only a field chain, no method call
                    if source.children().any(|c| c.kind() == K::ArgList) {
                        return true;
                    }
                    match ft.type_of(source) {
                        Type::ObjectRef(_) | Type::GenericObjectRef => false,
                        Type::Void(v) => !v.to_ascii_uppercase().contains("CX_"),
                        _ => true,
                    }
                })
                .map(|(stmt, _)| statement_span(&Statement::cast(stmt).unwrap()))
                .collect::<Vec<_>>()
        });
        for span in reports {
            cx.report(span, "Use a message class (SE91) instead of inline text or variable");
        }
    }
}

declare_rule!(UseMessageClass);
