//! `constant_classes`: constant classes in sync with the fixed values of
//! a domain.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::info::Visibility;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "constant_classes",
    title: "Validate constant classes",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide],
    severity: Severity::Warning,
    description: "For each domain in `mapping`, checks that the class holds exactly one public \
                  constant per fixed value of the domain: missing class, missing, extra or \
                  non-public constants, optionally the exact type and a constant with the \
                  domain name. Does nothing without a mapping.",
    bad_example: "\" mapping: domain zstatus (values A, B), class zcl_status\nCLASS zcl_status DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    CONSTANTS a TYPE zstatus VALUE 'A'.\nENDCLASS.",
    good_example: "CLASS zcl_status DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    CONSTANTS a TYPE zstatus VALUE 'A'.\n    CONSTANTS b TYPE zstatus VALUE 'B'.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "mapping",
        description: "Domain-class pairs: `domain`, `class`, optionally `use_exact_type` (the \
                      constants must have the domain as type) and `constant_for_domain_name` \
                      (a constant whose value is the domain name).",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mapping {
    pub domain: String,
    pub class: String,
    #[serde(alias = "useExactType")]
    pub use_exact_type: bool,
    #[serde(alias = "constantForDomainName")]
    pub constant_for_domain_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConstantClasses {
    pub mapping: Vec<Mapping>,
}

impl Rule for ConstantClasses {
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
        if self.mapping.is_empty() {
            return;
        }
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let obj = registry.object(object);
        if obj.object_type != "DOMA" || registry.first_file(object) != Some(cx.file.id) {
            return;
        }
        let Some(entry) = self.mapping.iter().find(|m| m.domain.eq_ignore_ascii_case(&obj.name)) else {
            return;
        };
        let Some(class) = registry.find("CLAS", &entry.class) else {
            cx.report(
                Span::empty(0),
                format!(
                    "Constant class pattern implementation {} missing for domain {}",
                    entry.class, entry.domain
                ),
            );
            return;
        };
        let Some(main) = registry.first_file(class) else { return };
        let main_info = registry.info(main);
        let Some(def) = main_info.classes.iter().find(|c| c.is_global && c.name.is(&entry.class)) else {
            return;
        };
        let at_start = main_info.first_statement.unwrap_or(Span::empty(0));
        let values = &registry.info(cx.file.id).domain_values;
        let mut findings: Vec<(Span, String)> = Vec::new();
        if values.is_empty() {
            findings.push((
                at_start,
                format!(
                    "Domain {} does not contain any fixed values. Either add some values or disable this check",
                    entry.domain
                ),
            ));
        }
        let mut name_constant_found = false;
        for constant in &def.constants {
            let name = &constant.name.name;
            if entry.constant_for_domain_name.as_deref() == Some(name.as_str()) {
                if constant.value != entry.domain.to_uppercase() {
                    findings.push((
                        constant.name.span,
                        format!("Constant value {} must match domain name {} ", constant.value, entry.domain),
                    ));
                }
                name_constant_found = true;
                continue;
            }
            if entry.use_exact_type && !constant.type_name.eq_ignore_ascii_case(&entry.domain) {
                findings.push((
                    constant.name.span,
                    format!("Use exact type {} instead of {}", entry.domain, constant.type_name),
                ));
            }
            if constant.visibility != Visibility::Public {
                findings.push((constant.name.span, format!("Constant {name} should be public")));
            }
            if !values.contains(&constant.value) {
                findings.push((
                    constant.name.span,
                    format!("Extra constant {name} found which is not present in domain {}", entry.domain),
                ));
            }
        }
        for value in values {
            if !def.constants.iter().any(|c| &c.value == value) {
                findings.push((at_start, format!("Missing constant for {value} (domain {})", entry.domain)));
            }
        }
        if let Some(name) = &entry.constant_for_domain_name
            && !name_constant_found
        {
            findings.push((
                at_start,
                format!("Missing constant {name} for name of domain {}", entry.domain),
            ));
        }
        for (span, message) in findings {
            cx.report_in(main, span, message, None);
        }
    }
}

declare_rule!(ConstantClasses);
