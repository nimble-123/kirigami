//! `fm_global_parameters_obsolete`: function modules with global parameters.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static MAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.fugr\.(#\w+#)?sapl").expect("valid"));

static META: Meta = Meta {
    id: "fm_global_parameters_obsolete",
    title: "FM Global Parameters Obsolete",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports function modules with the obsolete global parameters \
                  (`GLOBAL_FLAG` in the function group's metadata), in the main program of the \
                  function group.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FmGlobalParametersObsolete {}

impl Rule for FmGlobalParametersObsolete {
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
        // the main program: `zfoo.fugr.saplzfoo.abap`, also with a namespace
        let is_main = cx.file.name.is_some_and(|n| n.object_type == "FUGR")
            && cx.file.path.ends_with(".abap")
            && MAIN.is_match(cx.file.path);
        if !is_main {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let names: Vec<String> = registry
            .files_of(object)
            .flat_map(|(_, info)| info.function_modules.iter())
            .filter(|m| m.global_parameters)
            .map(|m| m.name.clone())
            .collect();
        for name in names {
            cx.report(Span::empty(0), format!("Function Module \"{name}\" uses obsolete global parameters"));
        }
    }
}

declare_rule!(FmGlobalParametersObsolete);
