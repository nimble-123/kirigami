//! `method_overwrites_builtin`: methods named like a built-in function.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_semantic::builtin;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "method_overwrites_builtin",
    title: "Method name overwrites builtin function",
    group: Group::Naming,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports methods of classes whose name is that of a built-in function such as \
                  `matches` or `lines`: inside the class the method hides the function. \
                  Methods of interfaces are not checked.",
    bad_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS matches.\nENDCLASS.\n\nCLASS lcl IMPLEMENTATION.\n  METHOD matches.\n  ENDMETHOD.\nENDCLASS.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MethodOverwritesBuiltin {}

impl Rule for MethodOverwritesBuiltin {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &kirigami_parser::abap::ast::SourceFile, cx: &mut Context<'_>) {
        let info = cx.registry.info(cx.file.id);
        let found: Vec<_> = info
            .classes
            .iter()
            .flat_map(|c| &c.methods)
            .filter(|m| builtin::is_function(&m.name.name))
            .map(|m| {
                (
                    m.name.span,
                    format!("Method name \"{}\" overwrites built-in SAP function name", m.name.name),
                )
            })
            .collect();
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(MethodOverwritesBuiltin);
