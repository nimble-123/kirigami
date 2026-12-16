//! `slow_parameter_passing`: an importing parameter passed by value that the
//! method never changes.

use crate::util::{token_span, write_targets};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use kirigami_semantic::info::ParamDirection;
use kirigami_semantic::symbols::opener_name;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "slow_parameter_passing",
    title: "Slow parameter passing",
    group: Group::Performance,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports importing parameters passed by value (`VALUE( … )`) that the method \
                  never writes to: passing by reference is faster. Methods of interfaces \
                  (`zif~meth`) are not checked; only parameters whose method is defined and \
                  implemented in the same file.",
    bad_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS foo IMPORTING VALUE(sdf) TYPE string.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD foo.\n    WRITE sdf.\n  ENDMETHOD.\nENDCLASS.",
    good_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS foo IMPORTING sdf TYPE string.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD foo.\n    WRITE sdf.\n  ENDMETHOD.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SlowParameterPassing {}

/// The name each write target starts with, in upper case.
fn written_names(method: &SyntaxNode) -> HashSet<String> {
    let mut out = HashSet::new();
    for stmt in method.descendants().filter_map(Statement::cast) {
        let mut targets = write_targets(&stmt);
        let node = stmt.syntax();
        match stmt.kind() {
            // the operand they change in place
            K::TranslateStmt
            | K::CondenseStmt
            | K::ShiftStmt
            | K::OverlayStmt
            | K::SortStmt
            | K::DeleteInternalStmt
            | K::ModifyInternalStmt => {
                targets.extend(node.children().find(|n| n.kind() == K::PathExpr));
            }
            // `REPLACE … IN target`
            K::ReplaceStmt => {
                let mut after_in = false;
                for e in node.children_with_tokens() {
                    match e {
                        NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                            after_in = t.text().eq_ignore_ascii_case("IN");
                        }
                        NodeOrToken::Node(n) if after_in && n.kind() == K::PathExpr => {
                            targets.push(n);
                            after_in = false;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        for target in targets {
            if target.kind() != K::PathExpr {
                continue;
            }
            if let Some(t) = target
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|t| !t.kind().is_trivia())
                .filter(|t| t.kind() == K::Ident)
            {
                out.insert(t.text().trim_start_matches('!').to_ascii_uppercase());
            }
        }
    }
    out
}

/// The tokens of a file, without trivia.
fn tokens(file: &SourceFile) -> Vec<SyntaxToken> {
    file.syntax()
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

impl Rule for SlowParameterPassing {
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
        let info = cx.registry.info(cx.file.id);
        let mut found: Vec<(Span, String)> = Vec::new();
        for imp in file
            .syntax()
            .descendants()
            .filter(|n| n.kind() == K::ClassImplementationBlock)
        {
            let Some(class) = opener_name(&imp) else { continue };
            let Some(def) = info.classes.iter().find(|c| c.name.is(&class)) else {
                continue;
            };
            for method in imp.descendants().filter(|n| n.kind() == K::MethodBlock) {
                let Some(name) = opener_name(&method) else { continue };
                if name.contains('~') {
                    continue;
                }
                let Some(m) = def.methods.iter().find(|m| m.name.is(&name)) else {
                    continue;
                };
                let params: Vec<_> = m
                    .parameters
                    .iter()
                    .filter(|p| p.direction == ParamDirection::Importing && p.by_value)
                    .collect();
                if params.is_empty() {
                    continue;
                }
                let written = written_names(&method);
                for p in params {
                    if !written.contains(&p.name.name.to_ascii_uppercase()) {
                        found.push((p.name.span, p.name.name.clone()));
                    }
                }
            }
        }
        if found.is_empty() {
            return;
        }
        let all = tokens(file);
        for (span, name) in found {
            // `VALUE(name)` becomes `name`
            let fix = all
                .iter()
                .position(|t| token_span(t).start == span.start)
                .and_then(|i| {
                    let (v, open, close) = (all.get(i.checked_sub(2)?)?, all.get(i - 1)?, all.get(i + 1)?);
                    (v.text().eq_ignore_ascii_case("VALUE") && open.text() == "(" && close.text() == ")")
                        .then(|| {
                            let range = Span::new(token_span(v).start, token_span(close).end);
                            let text = all[i].text().to_string();
                            Fix {
                                title: "Pass by reference".into(),
                                edits: vec![TextEdit::replace(range, text)],
                                safe: false,
                            }
                        })
                });
            // the span of the identifier without the escape `!`
            let message = format!("Parameter {name} passed by VALUE but not changed");
            match fix {
                Some(fix) => cx.report_with_fix(span, message, fix),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(SlowParameterPassing);
