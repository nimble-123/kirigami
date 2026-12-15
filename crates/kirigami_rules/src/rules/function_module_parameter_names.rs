//! `function_module_parameter_names`: patterns for function module
//! parameter names.

use crate::naming::{self, Pattern, PatternKind, Patterns};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::info::{FmDirection, FunctionModule};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "function_module_parameter_names",
    title: "Function module parameter naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for function module parameter names. \
                  The parameters are defined in the function group's metadata, so the findings are at \
                  the start of the function module's file.",
    bad_example: "FUNCTION foo.\n*\"  IMPORTING\n*\"     VALUE(bar) TYPE I\nENDFUNCTION.",
    good_example: "FUNCTION foo.\n*\"  IMPORTING\n*\"     VALUE(iv_bar) TYPE I\nENDFUNCTION.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "importing", description: "The pattern for importing parameters (default `^I._.+$`)." },
        OptionDoc { name: "exporting", description: "The pattern for exporting parameters (default `^E._.+$`)." },
        OptionDoc { name: "changing", description: "The pattern for changing parameters (default `^C._.+$`)." },
        OptionDoc { name: "tables", description: "The pattern for tables parameters (default `^T._.+$`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FunctionModuleParameterNames {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    pub importing: String,
    pub exporting: String,
    pub changing: String,
    pub tables: String,
    #[serde(skip)]
    compiled: [Pattern; 4],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for FunctionModuleParameterNames {
    fn default() -> FunctionModuleParameterNames {
        FunctionModuleParameterNames {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            importing: "^I._.+$".into(),
            exporting: "^E._.+$".into(),
            changing: "^C._.+$".into(),
            tables: "^T._.+$".into(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

/// The part of a function group's file that holds the module's source,
/// like abaplint's `getModuleFile`.
fn module_part(module: &FunctionModule) -> String {
    module.name.to_ascii_lowercase().replace('/', "#")
}

/// Whether the part is the function group's main program (`SAPL…`).
fn is_main_part(part: &str) -> bool {
    let mut rest = part;
    if let Some(r) = rest.strip_prefix('#')
        && let Some(end) = r.find('#')
    {
        rest = &r[end + 1..];
    }
    rest.starts_with("sapl")
}

impl FunctionModuleParameterNames {
    fn check(&self, module: &FunctionModule, cx: &mut Context<'_>) {
        let ignored = self.ignored.get(&self.ignore_patterns);
        for (name, direction) in &module.parameters {
            let (i, source) = match direction {
                FmDirection::Importing => (0, &self.importing),
                FmDirection::Exporting => (1, &self.exporting),
                FmDirection::Changing => (2, &self.changing),
                FmDirection::Tables => (3, &self.tables),
            };
            if naming::violates(name, self.compiled[i].get(source), self.pattern_kind, &self.ignore_names, ignored) {
                let message = match self.pattern_kind {
                    PatternKind::Required => format!("Function module parameter name does not match pattern {source}: {name}"),
                    PatternKind::Forbidden => format!("Function module parameter name must not match pattern {source}: {name}"),
                };
                cx.report(Span::empty(0), message);
            }
        }
    }
}

impl Rule for FunctionModuleParameterNames {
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
        let registry = cx.registry;
        let Some(name) = cx.file.name.filter(|n| n.object_type == "FUGR" && n.language == Language::Abap) else {
            return;
        };
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let Some(info) = registry.files_of(object).map(|(_, i)| i).find(|i| !i.function_modules.is_empty()) else {
            return;
        };
        let parts: Vec<&str> = registry
            .object(object)
            .files
            .iter()
            .filter_map(|&f| registry.name_of(f))
            .filter(|n| n.language == Language::Abap)
            .filter_map(|n| n.part.as_deref())
            .collect();
        let part = name.part.as_deref().unwrap_or("");
        let main = is_main_part(part) && parts.iter().find(|p| is_main_part(p)) == Some(&part);
        for module in &info.function_modules {
            let own = module_part(module);
            if part == own || (main && !parts.contains(&own.as_str())) {
                self.check(module, cx);
            }
        }
    }
}

declare_rule!(FunctionModuleParameterNames);
