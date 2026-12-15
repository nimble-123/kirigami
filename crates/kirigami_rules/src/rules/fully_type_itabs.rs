//! `fully_type_itabs`: internal tables without table type or key.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "fully_type_itabs",
    title: "Fully type internal tables",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `DATA` and `TYPES` of internal tables without a table type \
                  (`TYPE TABLE OF`) or without a table key.",
    bad_example: "DATA lt_foo TYPE TABLE OF ty.\nDATA lt_bar TYPE STANDARD TABLE OF ty.",
    good_example: "DATA lt_foo TYPE STANDARD TABLE OF ty WITH EMPTY KEY.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "ignore_local_variables",
        description: "Ignore `DATA` in methods, forms and function modules.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FullyTypeItabs {
    pub ignore_local_variables: bool,
}

impl Rule for FullyTypeItabs {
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
        for stmt in file.statements() {
            match stmt.kind() {
                K::TypesStmt => {}
                K::DataStmt => {
                    if self.ignore_local_variables
                        && stmt.syntax().ancestors().any(|n| {
                            matches!(n.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock)
                        })
                    {
                        continue;
                    }
                }
                _ => continue,
            }
            let Some(decl) = stmt.syntax().children().find(|n| n.kind() == K::Declaration) else {
                continue;
            };
            let Some(spec) = decl.children().find(|n| n.kind() == K::TypeSpec) else { continue };
            let direct: Vec<String> = spec
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .filter(|t| t.kind() == K::Keyword)
                .map(|t| t.text().to_ascii_uppercase())
                .collect();
            let range = direct.windows(2).any(|w| w[0] == "RANGE" && w[1] == "OF");
            if !range && !direct.iter().any(|w| w == "TABLE") {
                continue;
            }
            // The `TYPE` or `LIKE` before the type.
            let Some(keyword) = spec
                .siblings_with_tokens(rowan::Direction::Prev)
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Keyword)
            else {
                continue;
            };
            let concat = format!(
                "{} {}",
                keyword.text().to_ascii_uppercase(),
                spec.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !t.kind().is_trivia())
                    .map(|t| t.text().to_ascii_uppercase())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let message = if concat.contains("TYPE TABLE OF") {
                "Specify table type"
            } else if concat.contains(" TABLE FOR ")
                || concat.contains(" WITH ")
                || concat.contains(" RANGE OF ")
            {
                continue;
            } else {
                "Specify table key"
            };
            found.push((token_span(&keyword), message));
        }
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(FullyTypeItabs);
