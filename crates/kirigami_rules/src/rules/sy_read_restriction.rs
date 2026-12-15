//! `sy_read_restriction`: reads of system fields ABAP Cloud does not
//! allow.

use crate::util::{token_span, write_targets};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "sy_read_restriction",
    title: "SY field read restriction",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "In ABAP Cloud (`cloud = true`) only 17 system fields may be read; reports \
                  reads of the others. Writes are the business of `sy_modification`.",
    bad_example: "lv = sy-uname.",
    good_example: "IF sy-subrc = 0. ENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

const CLOUD_ALLOWED: &[&str] = &[
    "SY-BATCH", "SY-DBCNT", "SY-FDPOS", "SY-INDEX", "SY-LANGU", "SY-MANDT", "SY-MSGID", "SY-MSGNO",
    "SY-MSGTY", "SY-MSGV1", "SY-MSGV2", "SY-MSGV3", "SY-MSGV4", "SY-SUBRC", "SY-SYSID", "SY-TABIX",
    "SY-UNAME",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SyReadRestriction {}

impl Rule for SyReadRestriction {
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
        if !cx.settings.cloud {
            return;
        }
        let mut written = HashSet::new();
        for stmt in file.statements() {
            for target in write_targets(&stmt) {
                if let Some(t) = target.first_token() {
                    written.insert(t.text_range());
                }
            }
        }
        let tokens: Vec<_> = file
            .syntax()
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia() && t.kind() != K::Pragma)
            .collect();
        let mut out = Vec::new();
        for w in tokens.windows(3) {
            let [sy, dash, field] = w else { continue };
            if !sy.text().eq_ignore_ascii_case("SY")
                || dash.text() != "-"
                || sy.text_range().end() != dash.text_range().start()
                || dash.text_range().end() != field.text_range().start()
                || written.contains(&sy.text_range())
            {
                continue;
            }
            let name = format!("SY-{}", field.text().to_uppercase());
            if !CLOUD_ALLOWED.contains(&name.as_str()) {
                out.push((token_span(sy), name));
            }
        }
        for (span, name) in out {
            cx.report(span, format!("SY field \"{name}\" cannot be read in language version Cloud"));
        }
    }
}

declare_rule!(SyReadRestriction);
