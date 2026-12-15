//! `use_new`: `CREATE OBJECT` where `NEW` would do.

use crate::util::{concat_node, concat_tokens, has_direct_keyword, node_span, statement_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "use_new",
    title: "Use NEW",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `CREATE OBJECT` that can be written as `NEW`. Not reported: dynamic \
                  types, `EXCEPTIONS`, `AREA HANDLE`, and statements that use the target \
                  (`CREATE OBJECT ref EXPORTING a = ref->b`).",
    bad_example: "CREATE OBJECT ref.",
    good_example: "ref = NEW #( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UseNew {}

fn group(stmt: &Statement, word: &str) -> Option<kirigami_parser::abap::SyntaxNode> {
    stmt.syntax().children().filter(|n| n.kind() == K::ParamGroup).find(|g| {
        crate::util::direct_tokens(g)
            .next()
            .is_some_and(|t| t.text().eq_ignore_ascii_case(word))
    })
}

fn fix(stmt: &Statement, cx: &Context<'_>) -> Option<Fix> {
    let target = stmt.syntax().children().find(|n| n.kind() == K::PathExpr)?;
    let target = concat_node(&target);
    let ty = stmt
        .syntax()
        .children()
        .find(|n| n.kind() == K::TypeName)
        .map_or("#".to_string(), |t| t.text().to_string().trim().to_string());
    let params = group(stmt, "EXPORTING").and_then(|g| {
        let args: Vec<_> = g.children().filter(|n| n.kind() == K::NamedArg).collect();
        let first = node_span(args.first()?);
        let last = node_span(args.last()?);
        Some(format!("{} ", Span::new(first.start, last.end).text(cx.text())))
    });
    let period = stmt.period()?;
    let span = Span::new(statement_span(stmt).start, token_span(&period).end);
    Some(Fix::safe(
        "Use NEW",
        vec![TextEdit::replace(
            span,
            format!("{target} = NEW {ty}( {}).", params.unwrap_or_default()),
        )],
    ))
}

impl Rule for UseNew {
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
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") {
            return;
        }
        for stmt in file.statements().filter(|s| s.kind() == K::CreateObjectStmt) {
            if stmt.syntax().descendants().any(|n| n.kind() == K::Dynamic)
                || group(&stmt, "EXCEPTIONS").is_some()
                || has_direct_keyword(&stmt, "AREA")
            {
                continue;
            }
            let Some(target) = stmt.syntax().children().find(|n| n.kind() == K::PathExpr) else {
                continue;
            };
            if concat_tokens(&stmt).contains(&format!("{}->", concat_node(&target))) {
                continue;
            }
            let start = statement_span(&stmt).start;
            let at = Span::new(start, start);
            match fix(&stmt, cx) {
                Some(f) => cx.report_with_fix(at, "Use NEW #( ) to instantiate object.", f),
                None => cx.report(at, "Use NEW #( ) to instantiate object."),
            }
        }
    }
}

declare_rule!(UseNew);
