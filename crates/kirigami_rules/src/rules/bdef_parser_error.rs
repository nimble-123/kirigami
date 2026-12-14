//! `bdef_parser_error`: syntax errors in behavior definitions.

use crate::util::report_cds_parse_error;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use abap_syntax::cds::Dialect;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "bdef_parser_error",
    title: "BDEF parser error",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports syntax errors in behavior definitions (RAP). Like abaplint, one \
                  finding per file on its first line; the message names the first error.",
    bad_example: "define behavior for ZI_A\n{\n  create;",
    good_example: "define behavior for ZI_A\n{\n  create;\n}",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BdefParserError {}

impl Rule for BdefParserError {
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
        report_cds_parse_error(cx, "BDEF", |d| d == Dialect::Bdef);
    }
}

declare_rule!(BdefParserError);
