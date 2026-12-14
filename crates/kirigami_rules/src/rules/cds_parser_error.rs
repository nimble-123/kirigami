//! `cds_parser_error`: syntax errors in sources of the CDS family.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_parser_error",
    title: "CDS parser error",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports syntax errors in CDS views, metadata extensions, access controls, \
                  behavior definitions and service definitions. Like abaplint, one finding \
                  per file on its first line; the message names the first error.",
    bad_example: "define view entity ZI_A as select from za { key id, }",
    good_example: "define view entity ZI_A as select from za { key id }",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsParserError {}

impl Rule for CdsParserError {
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
        let first_line = Span::new(0, cx.file.lines.line_range(0).end as u32);
        match cx.file.source {
            Source::Cds(parse, _) => {
                if let Some(e) = parse.errors().first() {
                    let at = cx.file.lines.position(e.span.start);
                    let message = format!(
                        "CDS parser error: {} (line {}, column {})",
                        e.message, at.line, at.column
                    );
                    cx.report(first_line, message);
                }
            }
            Source::Unreadable(e) => {
                if cx
                    .file
                    .name
                    .is_some_and(|n| matches!(n.language, Language::Cds(_)))
                {
                    cx.report(Span::empty(0), format!("Cannot read the file: {e}"));
                }
            }
            Source::Abap(_) | Source::Xml => {}
        }
    }
}

declare_rule!(CdsParserError);
