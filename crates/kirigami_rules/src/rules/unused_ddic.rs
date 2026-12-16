//! `unused_ddic`: dictionary objects that nothing refers to.

use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::info::DDIC_PREFIX;
use kirigami_semantic::symbols::TYPE_PREFIX;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unused_ddic",
    title: "Unused DDIC",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports domains, data elements, tables, table types and views that no other \
                  dictionary object and no ABAP source of the project refers to by name: as a \
                  type, a database table or with `TABLES`.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedDdic {}

impl Rule for UnusedDdic {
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
        if !name.is_main()
            || name.language != Language::Xml
            || !matches!(name.object_type.as_str(), "DOMA" | "DTEL" | "TABL" | "TTYP" | "VIEW")
        {
            return;
        }
        let registry = cx.registry;
        let own = registry.object_of(cx.file.id);
        let object = name.object_name.to_ascii_uppercase();
        // only data elements refer to domains
        let keys = if name.object_type == "DOMA" {
            vec![format!("{DDIC_PREFIX}DOMA {object}")]
        } else {
            vec![format!("{TYPE_PREFIX}{object}"), format!("{DDIC_PREFIX}* {object}")]
        };
        let used = keys
            .iter()
            .any(|key| {
                // skipped objects, such as generated function groups, count:
                // abaplint checks them, it only does not report their findings
                registry.files_mentioning(key).any(|f| registry.object_of(f) != own)
            });
        if !used {
            cx.report(
                Span::empty(0),
                format!("{} {} not statically referenced", name.object_type, object),
            );
        }
    }
}

declare_rule!(UnusedDdic);
