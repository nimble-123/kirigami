//! `cds_field_order`: key fields first and associations last in CDS selects.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::Severity;
use abap_syntax::cds::Dialect;
use kirigami_parser::cds::SyntaxKind as K;
use kirigami_parser::cds::SyntaxNode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "cds_field_order",
    title: "CDS Field Order",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks that key fields come first and associations last in the element \
                  list of a CDS select.",
    bad_example: "define view entity test as select from source\n  association [1..1] to target as _Assoc on _Assoc.id = source.id\n{\n  field1,\n  key id,\n  _Assoc\n}",
    good_example: "define view entity test as select from source\n  association [1..1] to target as _Assoc on _Assoc.id = source.id\n{\n  key id,\n  field1,\n  _Assoc\n}",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsFieldOrder {}

fn first_ident(node: &SyntaxNode) -> Option<String> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident)
        .map(|t| t.text().to_ascii_uppercase())
}

/// The names of the associations and compositions: the alias, else the target.
fn association_names(root: &SyntaxNode) -> HashSet<String> {
    root.descendants()
        .filter(|n| n.kind() == K::AssociationDef)
        .filter_map(|a| {
            let source = a.children().find(|n| n.kind() == K::DataSource)?;
            source
                .children()
                .find(|n| n.kind() == K::Alias)
                .and_then(|alias| first_ident(&alias))
                .or_else(|| first_ident(&source))
        })
        .collect()
}

/// The element list of a select: a block of a definition with a select
/// source. abaplint does not look into union branches, which nest in the
/// first select.
fn is_select_block(block: &SyntaxNode) -> bool {
    block.parent().is_some_and(|p| p.children().any(|c| c.kind() == K::SelectSource))
}

impl Rule for CdsFieldOrder {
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
        let root = parse.syntax();
        let associations = association_names(&root);
        let mut out = Vec::new();
        for block in root.descendants().filter(|n| n.kind() == K::Block && is_select_block(n)) {
            let (mut non_key, mut association) = (false, false);
            for element in block.children().filter(|n| n.kind() == K::Element) {
                let is_key = element
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("key"));
                let is_association = element
                    .children()
                    .find(|n| n.kind() == K::PathExpr)
                    .and_then(|p| first_ident(&p))
                    .is_some_and(|name| associations.contains(&name));
                let Some(first) = element
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia())
                else {
                    continue;
                };
                let span = kirigami_parser::span_of(first.text_range());
                if is_key && non_key {
                    out.push((span, "Key fields must be listed before non-key fields"));
                }
                if !is_association && association {
                    out.push((span, "Associations must be listed last in the field list"));
                }
                non_key |= !is_key;
                association |= is_association;
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(CdsFieldOrder);
