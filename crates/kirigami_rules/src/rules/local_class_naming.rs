//! `local_class_naming`: patterns for the names of local classes.

use crate::naming::{self, Pattern, PatternKind, Patterns};
use crate::util::is_exception_class;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "local_class_naming",
    title: "Local class naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for local class names. \
                  Test classes use `test`, exception classes `exception`, all others `local`; \
                  an empty pattern turns the check off for that kind.",
    bad_example: "CLASS foo DEFINITION.\nENDCLASS.\nCLASS foo IMPLEMENTATION.\nENDCLASS.",
    good_example: "CLASS lcl_foo DEFINITION.\nENDCLASS.\nCLASS lcl_foo IMPLEMENTATION.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "local", description: "The pattern for local classes (default `^LCL_.+$`)." },
        OptionDoc { name: "exception", description: "The pattern for local exception classes (default `^LCX_.+$`)." },
        OptionDoc { name: "test", description: "The pattern for local test classes (default `^LTCL_.+$`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalClassNaming {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    pub local: String,
    pub exception: String,
    pub test: String,
    #[serde(skip)]
    compiled: [Pattern; 3],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for LocalClassNaming {
    fn default() -> LocalClassNaming {
        LocalClassNaming {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            local: "^LCL_.+$".into(),
            exception: "^LCX_.+$".into(),
            test: "^LTCL_.+$".into(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

impl Rule for LocalClassNaming {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &SourceFile, cx: &mut Context<'_>) {
        let ignored = self.ignored.get(&self.ignore_patterns);
        let info = cx.registry.info(cx.file.id);
        for def in info.classes.iter().filter(|d| !d.is_global) {
            let (i, source) = if def.for_testing {
                (0, &self.test)
            } else if is_exception_class(cx.registry, def) {
                (1, &self.exception)
            } else {
                (2, &self.local)
            };
            if source.is_empty() {
                continue;
            }
            let name = &def.name.name;
            if naming::violates(name, self.compiled[i].get(source), self.pattern_kind, &self.ignore_names, ignored) {
                cx.report(def.name.span, naming::message("Local class name", self.pattern_kind, source, name));
            }
        }
    }
}

declare_rule!(LocalClassNaming);
