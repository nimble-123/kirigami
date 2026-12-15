//! `prefer_raise_message`: `RAISE EXCEPTION` with `TEXT` or `TEXTID`.

use crate::util::{concat_node, concat_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "prefer_raise_message",
    title: "Prefer RAISE EXCEPTION with MESSAGE",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `RAISE EXCEPTION` statements that supply the parameter `TEXT` or \
                  `TEXTID`. A message class keeps the text translatable and findable by \
                  where-used.",
    bad_example: "RAISE EXCEPTION TYPE zcx_error\n  EXPORTING text = 'hello world'.",
    good_example: "RAISE EXCEPTION TYPE zcx_error MESSAGE e001(zclass).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "ignore_exception_classes",
        description: "Exception classes to leave alone, case insensitive.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferRaiseMessage {
    pub ignore_exception_classes: Vec<String>,
}

impl Rule for PreferRaiseMessage {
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
        for stmt in file.statements() {
            if stmt.kind() != K::RaiseExceptionStmt {
                continue;
            }
            let concat = concat_tokens(&stmt).to_uppercase();
            if !(concat.starts_with("RAISE EXCEPTION ") || concat.starts_with("RAISE RESUMABLE EXCEPTION "))
                || concat.contains(" MESSAGE")
            {
                continue;
            }
            let node = stmt.syntax();
            let new = node.children().find(|n| {
                n.kind() == K::ConstructorExpr
                    && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"))
            });
            let (class, params): (Option<SyntaxNode>, Vec<SyntaxNode>) = match &new {
                Some(new) => (
                    new.children().find(|n| n.kind() == K::TypeName),
                    new.children().filter(|n| n.kind() == K::NamedArg).collect(),
                ),
                None => (
                    node.children().find(|n| n.kind() == K::TypeName),
                    node.children()
                        .filter(|n| n.kind() == K::ParamGroup)
                        .take(1)
                        .flat_map(|g| g.children().filter(|n| n.kind() == K::NamedArg))
                        .collect(),
                ),
            };
            let class = match (&new, class) {
                (_, Some(c)) => concat_node(&c),
                // `NEW #( ... )`
                (Some(_), None) => "#".to_string(),
                (None, None) => continue,
            };
            if self.ignore_exception_classes.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
                continue;
            }
            let name = params.iter().find_map(|p| {
                let name = p.first_child_or_token().map(|e| match e {
                    rowan::NodeOrToken::Node(n) => concat_node(&n),
                    rowan::NodeOrToken::Token(t) => t.text().to_string(),
                })?;
                let name = name.to_uppercase();
                (name == "TEXT" || name == "TEXTID").then_some(name)
            });
            if let Some(name) = name {
                out.push((
                    statement_span(&stmt),
                    format!("Prefer RAISE EXCEPTION with MESSAGE, {class} raised with parameter {name}"),
                ));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(PreferRaiseMessage);
