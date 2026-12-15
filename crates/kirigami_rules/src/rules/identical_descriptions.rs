//! `identical_descriptions`: objects of one type with the same description,
//! function modules of one group with the same short text.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "identical_descriptions",
    title: "Identical descriptions",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports classes, interfaces, domains and data elements with the description \
                  of another object of the same type, and function groups whose function \
                  modules share a description. Case-insensitive, master language only; \
                  dependencies are skipped.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IdenticalDescriptions {}

const TYPES: &[&str] = &["INTF", "CLAS", "DOMA", "DTEL"];

impl Rule for IdenticalDescriptions {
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
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let obj = registry.object(object);
        let info = registry.info(cx.file.id);
        if !info.metadata || cx.file.name.is_none_or(|n| !n.is_main()) {
            return;
        }
        let end = cx.file.lines.line_range(0).end as u32;
        let span = Span::new(0, end);
        let description = |o: usize| {
            registry
                .files_of(o)
                .find(|(_, i)| i.metadata)
                .and_then(|(_, i)| i.description.as_deref())
                .filter(|d| !d.is_empty())
                .map(str::to_uppercase)
        };
        if TYPES.contains(&obj.object_type.as_str())
            && let Some(own) = description(object)
        {
            let name = obj.name.to_ascii_uppercase();
            let other = registry.objects().iter().enumerate().find(|(id, o)| {
                !o.dependency
                    && o.object_type == obj.object_type
                    && !o.name.eq_ignore_ascii_case(&name)
                    && description(*id).as_deref() == Some(own.as_str())
            });
            if let Some((_, o)) = other {
                cx.report(span, format!("Identical description: {}", o.name.to_ascii_uppercase()));
            }
        }
        if obj.object_type == "FUGR" {
            let mut seen = std::collections::HashSet::new();
            let duplicate = info
                .function_modules
                .iter()
                .filter_map(|f| f.short_text.as_deref().filter(|d| !d.is_empty()))
                .any(|d| !seen.insert(d.to_uppercase()));
            if duplicate {
                cx.report(
                    span,
                    format!(
                        "FUGR {} contains function modules with identical descriptions",
                        obj.name.to_ascii_uppercase()
                    ),
                );
            }
        }
    }
}

declare_rule!(IdenticalDescriptions);
