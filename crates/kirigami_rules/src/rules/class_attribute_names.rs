//! `class_attribute_names`: patterns for attribute names of classes and
//! interfaces.

use crate::naming::{self, Pattern, PatternKind, Patterns};
use crate::util::is_exception_class;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::SourceFile;
use kirigami_semantic::info::{Attribute, AttributeLevel};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "class_attribute_names",
    title: "Class attributes naming",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for class variable names.",
    bad_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    DATA counter TYPE i.\nENDCLASS.",
    good_example: "CLASS zcl_foo DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    DATA mv_counter TYPE i.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "ignore_exceptions", description: "Ignore exception classes (default on)." },
        OptionDoc { name: "ignore_local", description: "Ignore local classes and interfaces (default on)." },
        OptionDoc { name: "ignore_interfaces", description: "Ignore interfaces (default off)." },
        OptionDoc { name: "statics", description: "The pattern for static attributes (default `^G._.+$`)." },
        OptionDoc { name: "instance", description: "The pattern for instance attributes (default `^M._.+$`)." },
        OptionDoc { name: "constants", description: "The pattern for constants (default empty: any name)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClassAttributeNames {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    #[serde(alias = "ignoreExceptions")]
    pub ignore_exceptions: bool,
    #[serde(alias = "ignoreLocal")]
    pub ignore_local: bool,
    #[serde(alias = "ignoreInterfaces")]
    pub ignore_interfaces: bool,
    pub statics: String,
    pub instance: String,
    pub constants: String,
    #[serde(skip)]
    compiled: [Pattern; 3],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for ClassAttributeNames {
    fn default() -> ClassAttributeNames {
        ClassAttributeNames {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            ignore_exceptions: true,
            ignore_local: true,
            ignore_interfaces: false,
            statics: "^G._.+$".into(),
            instance: "^M._.+$".into(),
            constants: String::new(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

impl ClassAttributeNames {
    fn check(&self, attributes: &[Attribute], cx: &mut Context<'_>) {
        let ignored = self.ignored.get(&self.ignore_patterns);
        for a in attributes {
            let (i, source) = match a.level {
                AttributeLevel::Instance => (0, &self.instance),
                AttributeLevel::Static => (1, &self.statics),
                AttributeLevel::Constant => (2, &self.constants),
            };
            let name = &a.name.name;
            if naming::violates(name, self.compiled[i].get(source), self.pattern_kind, &self.ignore_names, ignored) {
                let verb = match self.pattern_kind {
                    PatternKind::Required => "does not match",
                    PatternKind::Forbidden => "must not match",
                };
                cx.report(a.name.span, format!("Class attribute name \"{name}\" {verb} pattern {source}"));
            }
        }
    }
}

impl Rule for ClassAttributeNames {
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
        for def in &info.classes {
            if (!def.is_global && self.ignore_local)
                || (self.ignore_exceptions && is_exception_class(cx.registry, def))
            {
                continue;
            }
            self.check(&def.attributes, cx);
        }
        if !self.ignore_interfaces {
            for def in &info.interfaces {
                if !def.is_global && self.ignore_local {
                    continue;
                }
                self.check(&def.attributes, cx);
            }
        }
    }
}

declare_rule!(ClassAttributeNames);
