//! `cds_association_name`: association names start with an underscore.

use crate::{Context, Group, Interests, Meta, Rule, Source, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use abap_syntax::cds::Dialect;
use kirigami_parser::cds::SyntaxKind as K;
use kirigami_parser::cds::ast::AstNode;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_association_name",
    title: "CDS Association Name",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "CDS association names should start with an underscore. Compositions and \
                  associations without an alias are left out.",
    bad_example: "define view entity test as select from source\n  association [1..1] to target as Assoc on Assoc.id = source.id\n{ key id }",
    good_example: "define view entity test as select from source\n  association [1..1] to target as _Assoc on _Assoc.id = source.id\n{ key id }",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsAssociationName {}

impl Rule for CdsAssociationName {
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
        for def in parse.source_file().definitions() {
            for assoc in def.associations() {
                if assoc.is_composition() {
                    continue;
                }
                let Some(name) = assoc
                    .syntax()
                    .children()
                    .find(|n| n.kind() == K::DataSource)
                    .and_then(|ds| ds.children().find(|n| n.kind() == K::Alias))
                    .and_then(|a| {
                        a.children_with_tokens()
                            .filter_map(|e| e.into_token())
                            .filter(|t| t.kind() == K::Ident)
                            .last()
                    })
                else {
                    continue;
                };
                if !name.text().starts_with('_') {
                    let message = format!("CDS association name \"{}\" should start with an underscore", name.text());
                    let range = name.text_range();
                    cx.report(Span::new(range.start().into(), range.end().into()), message);
                }
            }
        }
    }
}

declare_rule!(CdsAssociationName);
