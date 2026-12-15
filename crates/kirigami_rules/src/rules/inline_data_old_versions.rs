//! `inline_data_old_versions`: inline declarations before 7.40 SP02.

use crate::{Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "inline_data_old_versions",
    title: "Inline data, old versions",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports inline declarations `DATA(x)` for releases before 7.40 SP02. \
                  kirigami supports 7.50 and later, where inline declarations are always \
                  allowed, so the rule reports nothing; it exists so that configurations \
                  from abaplint keep working.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InlineDataOldVersions {}

impl Rule for InlineDataOldVersions {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests::NONE
    }
}

declare_rule!(InlineDataOldVersions);
