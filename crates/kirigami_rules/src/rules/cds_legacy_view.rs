//! `cds_legacy_view`: `define view` without `entity`.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::cds::Dialect;
use abap_syntax::{Severity, Span};
use kirigami_parser::cds::SyntaxKind as K;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_legacy_view",
    title: "CDS Legacy View",
    group: Group::Upport,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Identifies CDS legacy views (`define view` with `@AbapCatalog.sqlViewName`); use \
                  `define view entity` instead. Legacy views are obsolete since release 7.55.",
    bad_example: "@AbapCatalog.sqlViewName: 'ZV_FOO'\ndefine view zfoo as select from ztab { key id }",
    good_example: "define view entity zfoo as select from ztab { key id }",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsLegacyView {}

impl Rule for CdsLegacyView {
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
        let Source::Cds(parse, Dialect::Ddls) = cx.file.source else { return };
        if !parse.errors().is_empty() {
            return;
        }
        if parse.source_file().definitions().next().is_some_and(|d| d.kind() == K::ViewDef) {
            let end = cx.file.lines.line_range(0).end as u32;
            cx.report(Span::new(0, end), "CDS Legacy View");
        }
    }
}

declare_rule!(CdsLegacyView);
