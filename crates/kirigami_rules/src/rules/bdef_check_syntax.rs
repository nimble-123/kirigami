//! `bdef_check_syntax`: implementation classes and entities of a behavior
//! definition that do not exist.

use crate::{Context, Group, Interests, Meta, Rule, Source, declare_rule};
use abap_syntax::{Severity, Span};
use abap_syntax::cds::Dialect;
use kirigami_parser::cds::ast::AstNode;
use kirigami_parser::cds::{SyntaxElement, SyntaxKind as K, SyntaxToken};
use kirigami_semantic::Registry;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "bdef_check_syntax",
    title: "BDEF syntax check",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports implementation classes (`implementation in class`) and entities \
                  (`define behavior for`) of a behavior definition that are in the error \
                  namespace but do not exist.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BdefCheckSyntax {}

/// The name that starts at `tokens[i]`: the tokens up to the next blank.
fn name_at(tokens: &[SyntaxToken], i: usize) -> Option<(String, Span)> {
    let first = tokens.get(i)?;
    let mut name = first.text().to_string();
    let mut end: u32 = first.text_range().end().into();
    for t in &tokens[i + 1..] {
        if u32::from(t.text_range().start()) != end || t.text() == ";" || t.text() == "{" {
            break;
        }
        name.push_str(t.text());
        end = t.text_range().end().into();
    }
    let start = first.text_range().start().into();
    Some((name, Span::new(start, start + first.text().len() as u32)))
}

/// A data definition that defines the entity, by object name, entity name
/// or SQL view name.
fn entity_exists(registry: &Registry, name: &str) -> bool {
    if registry.find("DDLS", name).is_some() {
        return true;
    }
    let upper = name.to_ascii_uppercase();
    registry
        .objects()
        .iter()
        .filter(|o| o.object_type == "DDLS")
        .flat_map(|o| o.files.iter())
        .map(|f| registry.info(*f))
        .any(|i| i.cds_entity.as_deref() == Some(&upper) || i.cds_sql_view.as_deref() == Some(&upper))
}

impl Rule for BdefCheckSyntax {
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
        let Source::Cds(parse, Dialect::Bdef) = cx.file.source else { return };
        if !parse.errors().is_empty() {
            return;
        }
        let root = parse.syntax();
        let tokens: Vec<SyntaxToken> = root
            .descendants_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|t| !t.kind().is_trivia())
            .collect();
        let registry = cx.registry;
        let namespace = &cx.settings.error_namespace;
        let mut out = Vec::new();
        let word = |i: usize, w: &str| tokens.get(i).is_some_and(|t| t.text().eq_ignore_ascii_case(w));
        for i in 0..tokens.len() {
            if word(i, "implementation")
                && word(i + 1, "in")
                && word(i + 2, "class")
                && let Some((name, span)) = name_at(&tokens, i + 3)
                && registry.find("CLAS", &name).is_none()
                && namespace.contains(&name)
            {
                out.push((span, format!("Implementation class \"{name}\" not found")));
            }
        }
        for def in parse.source_file().definitions() {
            if def.kind() != K::BehaviorDef {
                continue;
            }
            let first = def
                .syntax()
                .first_token()
                .filter(|t| t.text().eq_ignore_ascii_case("define"));
            let Some(name_node) = def.syntax().children().find(|n| n.kind() == K::Name) else {
                continue;
            };
            if first.is_none() {
                continue;
            }
            let name: String = name_node.text().to_string().split_whitespace().collect();
            if namespace.contains(&name) && !entity_exists(registry, &name) {
                let start = name_node.text_range().start().into();
                let token_len = name_node
                    .first_token()
                    .map_or(name.len(), |t| t.text().len());
                out.push((
                    Span::new(start, start + token_len as u32),
                    format!("Entity \"{name}\" not found"),
                ));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(BdefCheckSyntax);
