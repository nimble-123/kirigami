//! `parser_error`: syntax that kirigami does not recognize.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "parser_error",
    title: "Parser error",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports ABAP syntax that the parser does not recognize, and files that are \
                  not valid UTF-8.",
    bad_example: "DATA foo TYPE.",
    good_example: "DATA foo TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParserError {}

impl Rule for ParserError {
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
        match cx.file.source {
            Source::Abap(parse) => {
                for e in parse.errors() {
                    cx.report(e.span, e.message.clone());
                }
            }
            Source::Unreadable(e) => {
                let cds = cx
                    .file
                    .name
                    .is_some_and(|n| matches!(n.language, Language::Cds(_) | Language::Xml | Language::Json));
                if !cds {
                    cx.report(Span::empty(0), format!("Cannot read the file: {e}"));
                }
            }
            Source::Cds(..) | Source::Xml => {}
        }
    }
}

declare_rule!(ParserError);
