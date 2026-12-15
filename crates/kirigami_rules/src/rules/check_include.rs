//! `check_include`: `INCLUDE` statements and unused includes.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_include",
    title: "Check INCLUDEs",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports includes that are not found, `INCLUDE` of a main program, cyclic \
                  includes and includes no program uses. Includes `ZX*` (customer exits) \
                  are skipped.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_unused",
        description: "Do not report includes that no program uses.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckInclude {
    pub allow_unused: bool,
}

impl Rule for CheckInclude {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            files: true,
            ..Interests::NONE
        }
    }

    fn check_file(&self, cx: &mut Context<'_>) {
        let Some(name) = cx.file.name else { return };
        if !name.language.is_abap()
            || !matches!(name.object_type.as_str(), "PROG" | "CLAS" | "INTF" | "FUGR" | "TYPE")
        {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if name.object_type == "PROG"
            && name.object_name.to_ascii_uppercase().starts_with("ZX")
            && registry.files_of(object).any(|(_, i)| i.metadata && i.program_include)
        {
            return;
        }
        let graph = registry.include_graph();
        for (span, message) in graph.issues(cx.file.id) {
            cx.report(*span, message.clone());
        }
        if !self.allow_unused && graph.is_unused_include(cx.file.id) {
            cx.report(Span::empty(0), "INCLUDE not used anywhere");
        }
    }
}

declare_rule!(CheckInclude);
