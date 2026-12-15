//! `abapdoc_short_link`: ABAP Doc links that repeat the object's own name.

use crate::util::{StreamItem, statement_stream};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_short_link",
    title: "Use short form of ABAP Doc links",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports ABAP Doc links to components of the current global class or \
                  interface that repeat the object name: `{@link zif_foo.data:field}` can be \
                  written as `{@link .data:field}`. Checks ABAP Doc inside the definition of \
                  the global class or interface.",
    bad_example: "INTERFACE zif_foo PUBLIC.\n  \"! Same as {@link zif_foo.data:bar}\n  DATA foo TYPE string.\n  DATA bar TYPE string.\nENDINTERFACE.",
    good_example: "INTERFACE zif_foo PUBLIC.\n  \"! Same as {@link .data:bar}\n  DATA foo TYPE string.\n  DATA bar TYPE string.\nENDINTERFACE.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\{@link\s+((?:([a-z0-9_]+):)?([a-z0-9_/]+))\.").expect("valid"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocShortLink {}

impl Rule for AbapdocShortLink {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let Some(name) = cx.file.name.filter(|n| matches!(n.object_type.as_str(), "CLAS" | "INTF")) else {
            return;
        };
        let object_type = name.object_type.to_ascii_lowercase();
        let object_name = name.object_name.to_ascii_lowercase();
        let mut out = Vec::new();
        let mut definition = false;
        for item in statement_stream(file.syntax()) {
            match item {
                StreamItem::Statement(n) if matches!(n.kind(), K::ClassDefinitionStmt | K::InterfaceStmt) => {
                    definition = Statement::cast(n)
                        .and_then(|s| s.name())
                        .is_some_and(|s| s.to_ascii_lowercase() == object_name);
                }
                StreamItem::Statement(n) if matches!(n.kind(), K::EndClassStmt | K::EndInterfaceStmt) => {
                    definition = false;
                }
                StreamItem::Comment(t) if definition && t.text().starts_with("\"!") => {
                    let start: u32 = t.text_range().start().into();
                    for c in LINK.captures_iter(t.text()) {
                        let (Some(link), Some(target)) = (c.get(1), c.get(3)) else { continue };
                        if target.as_str().to_ascii_lowercase() != object_name
                            || c.get(2).is_some_and(|k| k.as_str().to_ascii_lowercase() != object_type)
                        {
                            continue;
                        }
                        let span = Span::new(start + link.start() as u32, start + link.end() as u32);
                        out.push((span, link.as_str().to_string()));
                    }
                }
                _ => {}
            }
        }
        for (span, link) in out {
            cx.report_with_fix(
                span,
                format!("Use short form of ABAP Doc link, remove \"{link}\""),
                Fix::safe("Use the short form", vec![TextEdit::delete(span)]),
            );
        }
    }
}

declare_rule!(AbapdocShortLink);
