//! `method_parameter_names`: patterns for method parameter names.

use crate::naming::{self, PatternKind, Pattern, Patterns};
use crate::util::is_exception_class;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use kirigami_semantic::info::{MethodDef, ParamDirection};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "method_parameter_names",
    title: "Method parameter naming conventions",
    group: Group::Naming,
    tags: &[],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for method parameter names. \
                  Regexes are case-insensitive. Event handlers are left out.",
    bad_example: "METHODS foo IMPORTING bar TYPE i.",
    good_example: "METHODS foo IMPORTING iv_bar TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "ignore_exceptions", description: "Ignore methods of exception classes (default on)." },
        OptionDoc { name: "importing", description: "The pattern for importing parameters (default `^I._.+$`)." },
        OptionDoc { name: "returning", description: "The pattern for returning parameters (default `^R._.+$`)." },
        OptionDoc { name: "changing", description: "The pattern for changing parameters (default `^C._.+$`)." },
        OptionDoc { name: "exporting", description: "The pattern for exporting parameters (default `^E._.+$`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MethodParameterNames {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    #[serde(alias = "ignoreExceptions")]
    pub ignore_exceptions: bool,
    pub importing: String,
    pub returning: String,
    pub changing: String,
    pub exporting: String,
    #[serde(skip)]
    compiled: [Pattern; 4],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for MethodParameterNames {
    fn default() -> MethodParameterNames {
        MethodParameterNames {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            ignore_exceptions: true,
            importing: "^I._.+$".into(),
            returning: "^R._.+$".into(),
            changing: "^C._.+$".into(),
            exporting: "^E._.+$".into(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

impl MethodParameterNames {
    fn check(&self, method: &MethodDef, cx: &mut Context<'_>) {
        let ignored = self.ignored.get(&self.ignore_patterns);
        for p in &method.parameters {
            let (i, source) = match p.direction {
                ParamDirection::Importing => (0, &self.importing),
                ParamDirection::Returning => (1, &self.returning),
                ParamDirection::Changing => (2, &self.changing),
                ParamDirection::Exporting => (3, &self.exporting),
            };
            let pattern = self.compiled[i].get(source);
            if naming::violates(&p.name.name, pattern, self.pattern_kind, &self.ignore_names, ignored) {
                let message = naming::message("Method parameter name", self.pattern_kind, source, &p.name.name);
                cx.report(p.name.span, message);
            }
        }
    }
}

impl Rule for MethodParameterNames {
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
        let info = cx.registry.info(cx.file.id);
        for def in &info.interfaces {
            for m in &def.methods {
                self.check(m, cx);
            }
        }
        for def in &info.classes {
            if self.ignore_exceptions && is_exception_class(cx.registry, def) {
                continue;
            }
            for m in def.methods.iter().filter(|m| !m.event_handler) {
                self.check(m, cx);
            }
        }
    }
}

declare_rule!(MethodParameterNames);
