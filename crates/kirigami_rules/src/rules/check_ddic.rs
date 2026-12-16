//! `check_ddic`: dictionary objects whose types cannot be resolved.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use kirigami_semantic::ddic::Ddic;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "check_ddic",
    title: "Check DDIC",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Checks that the types of domains, data elements, tables, table types and views \
                  can be resolved: a referenced object in the error namespace must exist, a \
                  predefined type must be valid. Objects outside the error namespace count as \
                  existing.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckDdic {}

/// The unknown types in the type, as abaplint walks it: components and
/// rows, not references.
fn unknowns(ty: &Type, out: &mut Vec<String>) {
    match ty {
        Type::Unknown(r) => out.push(r.to_string()),
        Type::Structure(c) => c.iter().for_each(|c| unknowns(&c.ty, out)),
        Type::Table(t) => unknowns(&t.row, out),
        _ => {}
    }
}

impl Rule for CheckDdic {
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
            || !matches!(
                name.object_type.as_str(),
                "DOMA" | "DTEL" | "TABL" | "TTYP" | "VIEW" | "ENQU" | "AUTH" | "TOBJ"
            )
        {
            return;
        }
        let namespace = &cx.settings.error_namespace;
        let in_namespace = |n: &str| namespace.contains(n);
        let ddic = Ddic::new(cx.registry, &in_namespace);
        let object = name.object_name.to_ascii_uppercase();
        let text = cx.text();
        let tag = |t: &str| {
            let open = format!("<{t}>");
            let start = text.find(&open)? + open.len();
            let end = start + text[start..].find('<')?;
            Some(text[start..end].trim().to_ascii_uppercase())
        };
        let ty = match name.object_type.as_str() {
            // the primary table of a lock object
            "ENQU" => match tag("ROOTTAB") {
                Some(t) => ddic.lookup_table_or_view(&t),
                None => return,
            },
            // the data element of an authorization check field
            "AUTH" => match tag("ROLLNAME") {
                Some(t) => ddic.lookup_data_element(&t),
                None => return,
            },
            // the table of a maintenance and transport object of type S
            "TOBJ" => match (tag("OBJECTNAME"), tag("OBJECTTYPE")) {
                (Some(t), Some(k)) if k == "S" => ddic.lookup_table_or_view(&t),
                _ => return,
            },
            _ => ddic.object_type(&name.object_type, &object, 0),
        };
        let mut found = Vec::new();
        unknowns(&ty, &mut found);
        for reason in found {
            cx.report(
                Span::empty(0),
                format!("Unknown/un-resolveable type in {object}: {reason}"),
            );
        }
    }
}

declare_rule!(CheckDdic);
