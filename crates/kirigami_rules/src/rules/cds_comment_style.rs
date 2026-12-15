//! `cds_comment_style`: obsolete `--` comments in CDS.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::Severity;
use abap_syntax::cds::Dialect;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_comment_style",
    title: "CDS Comment Style",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports comments starting with `--` in data definitions and metadata \
                  extensions; the style is obsolete, use `//`.",
    bad_example: "-- this is a comment",
    good_example: "// this is a comment",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsCommentStyle {}

impl Rule for CdsCommentStyle {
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
        let Source::Cds(parse, Dialect::Ddls | Dialect::Ddlx) = cx.file.source else { return };
        let spans: Vec<_> = parse
            .syntax()
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| t.kind().is_comment() && t.text().starts_with("--"))
            .map(|t| kirigami_parser::span_of(t.text_range()))
            .collect();
        for span in spans {
            cx.report(span, "Use \"//\" for comments instead of \"--\"");
        }
    }
}

declare_rule!(CdsCommentStyle);
