//! `types_naming`: a pattern for the names of `TYPES`.

use crate::naming::{self, DeclShape, Pattern};
use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "types_naming",
    title: "TYPES naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern for TYPES definitions. Components of structures \
                  and enumerations are left out. Does not run for type pools.",
    bad_example: "TYPES foo TYPE i.",
    good_example: "TYPES ty_foo TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc { name: "pattern", description: "The pattern for type names (default `^TY_.+$`)." }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TypesNaming {
    pub pattern: String,
    #[serde(skip)]
    compiled: Pattern,
}

impl Default for TypesNaming {
    fn default() -> TypesNaming {
        TypesNaming {
            pattern: "^TY_.+$".into(),
            compiled: Pattern::default(),
        }
    }
}

impl Rule for TypesNaming {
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
        let mut nesting = 0i32;
        for stmt in file.syntax().descendants().filter(|n| n.kind() == K::TypesStmt) {
            let Some((shape, name)) = naming::declaration(&stmt) else {
                continue;
            };
            let check = match shape {
                DeclShape::Plain => nesting == 0,
                DeclShape::Begin => {
                    nesting += 1;
                    nesting == 1
                }
                DeclShape::End => {
                    nesting -= 1;
                    false
                }
                DeclShape::Other => false,
            };
            if check && !regex.is_match(name.text()) {
                let message = format!("Bad TYPES naming, expected \"{}\", got \"{}\"", self.pattern, name.text());
                cx.report(token_span(&name), message);
            }
        }
    }
}

declare_rule!(TypesNaming);
