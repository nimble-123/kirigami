//! `abapdoc_shorttext_length`: ABAP Doc short texts longer than 60 characters.

use crate::util::{StreamItem, statement_stream, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "abapdoc_shorttext_length",
    title: "ABAP Doc shorttext too long",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports ABAP Doc short texts (`<p class=\"shorttext\">` or `<p \
                  class=\"shorttext synchronized\">`) longer than 60 characters. The text may \
                  span several lines; a line break counts as one blank, leading and trailing \
                  blanks do not count, and an entity like `&lt;` counts as one character.",
    bad_example: "INTERFACE zif_foo PUBLIC.\n  \"! <p class=\"shorttext synchronized\">Returns the name of the selected row in the table of the view</p>\n  METHODS name RETURNING VALUE(result) TYPE string.\nENDINTERFACE.",
    good_example: "INTERFACE zif_foo PUBLIC.\n  \"! <p class=\"shorttext synchronized\">Returns the name of the selected row</p>\n  METHODS name RETURNING VALUE(result) TYPE string.\nENDINTERFACE.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const MAX_LENGTH: usize = 60;

static SHORTTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<p\s[^>]*class\s*=\s*"shorttext(?:\s+synchronized)?"[^>]*>(.*?)</p>"#).expect("valid")
});
static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&(#[0-9]+|#x[0-9a-fA-F]+|[a-zA-Z]+);").expect("valid"));
static BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("valid"));

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AbapdocShorttextLength {}

fn check_block(block: &[SyntaxToken], out: &mut Vec<(Span, String)>) {
    if block.is_empty() {
        return;
    }
    let text = block.iter().map(|t| &t.text()[2..]).collect::<Vec<_>>().join("\n");
    for c in SHORTTEXT.captures_iter(&text) {
        let (Some(all), Some(inner)) = (c.get(0), c.get(1)) else { continue };
        let collapsed = BLANKS.replace_all(inner.as_str(), " ");
        let length = ENTITY.replace_all(collapsed.trim(), "_").encode_utf16().count();
        if length <= MAX_LENGTH {
            continue;
        }
        let index = text[..all.start()].matches('\n').count();
        out.push((
            token_span(&block[index]),
            format!("Shorttext must not exceed {MAX_LENGTH} characters, found {length}"),
        ));
    }
}

impl Rule for AbapdocShorttextLength {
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
        let lines = cx.file.lines;
        let mut out = Vec::new();
        let mut block: Vec<SyntaxToken> = Vec::new();
        for item in statement_stream(file.syntax()) {
            let doc = match item {
                StreamItem::Comment(t) if t.text().starts_with("\"!") => Some(t),
                _ => None,
            };
            let row = |t: &SyntaxToken| lines.line_of(t.text_range().start().into());
            let follows = match (&doc, block.last()) {
                (Some(t), Some(previous)) => row(t) == row(previous) + 1,
                _ => true,
            };
            if doc.is_none() || !follows {
                check_block(&block, &mut out);
                block.clear();
            }
            if let Some(t) = doc {
                block.push(t);
            }
        }
        check_block(&block, &mut out);
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(AbapdocShorttextLength);
