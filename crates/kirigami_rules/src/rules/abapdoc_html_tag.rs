//! `abapdoc_html_tag`: tag-like text in ABAP Doc that is no ABAP Doc tag.

use crate::util::{StreamItem, statement_stream};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_html_tag",
    title: "Unsupported HTML tag in ABAP Doc",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports tag-like text in ABAP Doc that is not one of the ABAP Doc tags p, \
                  em, strong, ul, ol, li, br, h1, h2 and h3: a field symbol or placeholder \
                  written as `<name>` is an unclosed tag, and the rendered documentation drops \
                  it. Write `&lt;name&gt;`. Checks ABAP Doc inside class definitions and \
                  interfaces and the block in front of them.",
    bad_example: "INTERFACE zif_foo PUBLIC.\n  \"! Returns the <name> of the selected row\n  METHODS name RETURNING VALUE(result) TYPE string.\nENDINTERFACE.",
    good_example: "INTERFACE zif_foo PUBLIC.\n  \"! Returns the &lt;name&gt; of the selected row\n  METHODS name RETURNING VALUE(result) TYPE string.\nENDINTERFACE.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const ALLOWED: &[&str] = &["p", "em", "strong", "ul", "ol", "li", "br", "h1", "h2", "h3"];

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"</?([a-zA-Z_][a-zA-Z0-9_.-]*(?::[a-zA-Z_][a-zA-Z0-9_.-]*)?)(\s[^<>]*)?/?>").expect("valid")
});

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocHtmlTag {}

fn check(token: &SyntaxToken, out: &mut Vec<(Span, String)>) {
    let start: u32 = token.text_range().start().into();
    for c in TAG.captures_iter(token.text()) {
        let (Some(all), Some(name)) = (c.get(0), c.get(1)) else { continue };
        if ALLOWED.contains(&name.as_str().to_ascii_lowercase().as_str()) {
            continue;
        }
        let name = name.as_str();
        out.push((
            Span::new(start + all.start() as u32, start + all.end() as u32),
            format!("HTML tag <{name}> is not supported in ABAP Doc, write &lt;{name}&gt;"),
        ));
    }
}

impl Rule for AbapdocHtmlTag {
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
        let mut out = Vec::new();
        let mut definition = false;
        // the ABAP Doc lines in front of CLASS ... DEFINITION or INTERFACE
        let mut header: Vec<SyntaxToken> = Vec::new();
        for item in statement_stream(file.syntax()) {
            match item {
                StreamItem::Statement(n) if matches!(n.kind(), K::ClassDefinitionStmt | K::InterfaceStmt) => {
                    for token in header.drain(..) {
                        check(&token, &mut out);
                    }
                    definition = true;
                }
                StreamItem::Statement(n) if matches!(n.kind(), K::EndClassStmt | K::EndInterfaceStmt) => {
                    definition = false;
                }
                StreamItem::Comment(t) if t.text().starts_with("\"!") => {
                    if definition {
                        check(&t, &mut out);
                    } else {
                        header.push(t);
                    }
                }
                _ => {
                    if !definition {
                        header.clear();
                    }
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(AbapdocHtmlTag);
