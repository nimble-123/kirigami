//! `no_public_attributes`: public attributes of classes and interfaces.

use crate::util::is_exception_class;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_semantic::info::{AttributeLevel, Visibility};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_public_attributes",
    title: "No public attributes",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports public attributes of classes and attributes of interfaces; \
                  constants and exception classes are fine. Expose data through methods.",
    bad_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    DATA count TYPE i.\nENDCLASS.",
    good_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get_count RETURNING VALUE(result) TYPE i.\n  PRIVATE SECTION.\n    DATA count TYPE i.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "allow_read_only",
            description: "Allow public attributes with `READ-ONLY`.",
        },
        OptionDoc {
            name: "ignore_test_classes",
            description: "Skip the test class include.",
        },
    ],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoPublicAttributes {
    pub allow_read_only: bool,
    pub ignore_test_classes: bool,
}

impl Rule for NoPublicAttributes {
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
        if self.ignore_test_classes && cx.file.path.contains(".testclasses.") {
            return;
        }
        let registry = cx.registry;
        let info = registry.info(cx.file.id);
        let mut found = Vec::new();
        for class in &info.classes {
            if is_exception_class(registry, class) {
                continue;
            }
            found.extend(class.attributes.iter().filter(|a| a.visibility == Visibility::Public));
        }
        for interface in &info.interfaces {
            found.extend(interface.attributes.iter());
        }
        for a in found {
            if (self.allow_read_only && a.read_only) || a.level == AttributeLevel::Constant {
                continue;
            }
            cx.report(
                a.name.span,
                format!("Public attributes are not allowed, attribute \"{}\"", a.name.name),
            );
        }
    }
}

declare_rule!(NoPublicAttributes);
