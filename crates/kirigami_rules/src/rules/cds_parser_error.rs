//! `cds_parser_error`: syntax errors in sources of the CDS family.

use crate::util::report_cds_parse_error;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use abap_syntax::cds::Dialect;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_parser_error",
    title: "CDS parser error",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports syntax errors in CDS views, metadata extensions, access controls and \
                  service definitions (behavior definitions: `bdef_parser_error`). Like abaplint, \
                  one finding per file on its first line; the message names the first error.",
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
        report_cds_parse_error(cx, "CDS", |d| d != Dialect::Bdef);
    }
}

declare_rule!(CdsParserError);
