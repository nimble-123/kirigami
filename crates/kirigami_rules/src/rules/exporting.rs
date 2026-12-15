//! `exporting`: `EXPORTING` that can be left out of a method call.

use crate::util::{direct_tokens, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "exporting",
    title: "EXPORTING can be omitted",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `EXPORTING` in a functional method call that passes nothing else \
                  (no `IMPORTING`, `CHANGING`, `RECEIVING` or `EXCEPTIONS`). The fix deletes it.",
    bad_example: "call_method( EXPORTING foo = bar ).",
    good_example: "call_method( foo = bar ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Exporting {}

impl Rule for Exporting {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            nodes: &[K::ArgList],
            ..Interests::NONE
        }
    }

    fn check_node(&self, node: &SyntaxNode, cx: &mut Context<'_>) {
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        let groups: Vec<_> = node.children().filter(|n| n.kind() == K::ParamGroup).collect();
        let Some(first) = groups.first() else { return };
        let Some(keyword) = direct_tokens(first).next() else { return };
        if !keyword.text().eq_ignore_ascii_case("EXPORTING") || groups.len() > 1 {
            return;
        }
        let Some(next) = keyword
            .siblings_with_tokens(rowan::Direction::Next)
            .skip(1)
            .find(|e| !e.kind().is_trivia())
        else {
            return;
        };
        let next_start = match &next {
            rowan::NodeOrToken::Node(n) => crate::util::node_span(n).start,
            rowan::NodeOrToken::Token(t) => token_span(t).start,
        };
        let span = token_span(&keyword);
        let fix = Fix::safe(
            "Remove EXPORTING",
            vec![TextEdit::delete(Span::new(span.start, next_start))],
        );
        cx.report_with_fix(span, "The EXPORTING keyword can be omitted", fix);
    }
}

declare_rule!(Exporting);
