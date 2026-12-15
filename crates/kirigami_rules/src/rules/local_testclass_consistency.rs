//! `local_testclass_consistency`: local test classes belong in the test
//! class include, and the class metadata must agree.

use crate::util::has_syntax_errors;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::info::ClassDef;
use kirigami_semantic::{FileInfo, Language, ObjectId, Registry};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "local_testclass_consistency",
    title: "Local testclass consistency",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks that the local test classes of a global class are in the test class \
                  include, and that `<WITH_UNIT_TESTS>` in the class metadata matches whether \
                  that include exists.",
    bad_example: "CLASS ltcl_test DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.\n  PRIVATE SECTION.\n    METHODS setup.\nENDCLASS.",
    good_example: "CLASS ltcl_test DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.\n  PRIVATE SECTION.\n    METHODS setup.\n    METHODS test FOR TESTING.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check_test_methods",
        description: "Report a local test class with DURATION or RISK LEVEL, not ABSTRACT, \
                      without a method FOR TESTING (own or from a local superclass).",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalTestclassConsistency {
    pub check_test_methods: bool,
}

impl Rule for LocalTestclassConsistency {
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
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if !name.language.is_abap() || has_syntax_errors(cx) {
            return;
        }
        let info = registry.info(cx.file.id);
        let mut out = Vec::new();
        if self.check_test_methods {
            for c in &info.classes {
                if c.is_global || !c.for_testing || c.is_abstract || !c.duration_or_risk {
                    continue;
                }
                if !has_test_methods(c, registry, object) {
                    out.push((c.name.span, format!("Local test class \"{}\" has no method FOR TESTING", c.name.name)));
                }
            }
        }
        if name.object_type == "CLAS" && name.part.as_deref() != Some("testclasses") {
            for c in info.classes.iter().filter(|c| !c.is_global && c.for_testing) {
                out.push((c.name.span, format!("Place local testclass \"{}\" in the testclass include", c.name.name)));
            }
        }
        if name.object_type == "CLAS" && name.is_main() {
            out.extend(metadata(registry, object, info));
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

/// The findings on `<WITH_UNIT_TESTS>`, which abaplint reports at the name
/// of the global class in the main file.
fn metadata(registry: &Registry, object: ObjectId, main: &FileInfo) -> Option<(Span, String)> {
    let class = main.classes.iter().find(|c| c.is_global)?;
    let mut xml = None;
    let mut testclasses = false;
    for (f, info) in registry.files_of(object) {
        let Some(n) = registry.name_of(f) else { continue };
        if n.language == Language::Xml && n.is_main() {
            xml = Some(info.with_unit_tests);
        } else if n.language.is_abap() {
            testclasses |= n.part.as_deref() == Some("testclasses");
        }
    }
    let message = match (xml?, testclasses) {
        (false, true) => "Has testclass, but XML does not set <WITH_UNIT_TESTS>",
        (true, false) => "Has <WITH_UNIT_TESTS> set in XML, but no testclasses",
        _ => return None,
    };
    Some((class.name.span, message.to_string()))
}

/// Whether the class or a local superclass has a method `FOR TESTING`; also
/// when a superclass is not a local class of the object.
fn has_test_methods(c: &ClassDef, registry: &Registry, object: ObjectId) -> bool {
    let mut visited = HashSet::new();
    let mut current = c;
    loop {
        if current.methods.iter().any(|m| m.for_testing) {
            return true;
        }
        let Some(sup) = current.superclass.as_ref().map(|s| s.to_ascii_uppercase()) else {
            return false;
        };
        if !visited.insert(sup.clone()) {
            return true;
        }
        let found = registry
            .files_of(object)
            .find_map(|(_, info): (_, &FileInfo)| info.class(&sup).filter(|d| !d.is_global));
        match found {
            Some(d) => current = d,
            None => return true,
        }
    }
}

declare_rule!(LocalTestclassConsistency);
