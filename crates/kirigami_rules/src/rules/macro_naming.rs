//! `macro_naming`: a pattern for macro names.

use crate::naming::Pattern;
use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "macro_naming",
    title: "Macro naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern for macro definitions. Does not run for type pools.",
    bad_example: "DEFINE something.\nEND-OF-DEFINITION.",
    good_example: "DEFINE _something.\nEND-OF-DEFINITION.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc { name: "pattern", description: "The pattern for macro names (default `^_.+$`)." }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MacroNaming {
    pub pattern: String,
    #[serde(skip)]
    compiled: Pattern,
}

impl Default for MacroNaming {
    fn default() -> MacroNaming {
        MacroNaming {
            pattern: "^_.+$".into(),
            compiled: Pattern::default(),
        }
    }
}

impl Rule for MacroNaming {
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
        if cx.file.name.is_some_and(|n| n.object_type == "TYPE") {
            return;
        }
        let Some(regex) = self.compiled.get(&self.pattern) else {
            return;
        };
        for stmt in file.syntax().descendants().filter(|n| n.kind() == K::DefineStmt) {
            let Some(name) = stmt
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() != K::Keyword && !t.kind().is_trivia())
            else {
                continue;
            };
            if !regex.is_match(name.text()) {
                let message = format!("Bad macro name naming, expected \"{}\", got \"{}\"", self.pattern, name.text());
                cx.report(token_span(&name), message);
            }
        }
    }
}

declare_rule!(MacroNaming);
