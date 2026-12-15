//! `check_abstract`: abstract and final classes, abstract methods in classes
//! that are not abstract.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_abstract",
    title: "Check abstract methods and classes",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports classes that are `ABSTRACT` and `FINAL` (test classes excepted) and \
                  abstract methods in classes that are not abstract. A class that only defines \
                  constants should be an interface.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckAbstract {}

impl Rule for CheckAbstract {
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
        let mut out = Vec::new();
        for class in &info.classes {
            if class.is_abstract {
                if class.is_final && !class.for_testing {
                    out.push((
                        class.name.span,
                        format!("Classes should not be ABSTRACT and FINAL: {}", class.name.name),
                    ));
                }
                continue;
            }
            for method in class.methods.iter().filter(|m| m.is_abstract) {
                out.push((
                    method.name.span,
                    format!("Abstract methods require abstract classes: {}", method.name.name),
                ));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(CheckAbstract);
