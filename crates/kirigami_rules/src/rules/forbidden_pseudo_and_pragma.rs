//! `forbidden_pseudo_and_pragma`: configured pseudo comments and pragmas.

use crate::util::{node_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::SyntaxNode;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "forbidden_pseudo_and_pragma",
    title: "Forbidden pseudo comments and pragma",
    group: Group::Other,
    tags: &[Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the pragmas in `pragmas` and the comments that contain one of the \
                  texts in `pseudo` (case-insensitive); the fix removes them.",
    bad_example: "DATA i TYPE i. \"#EC *",
    good_example: "DATA i TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pseudo", description: "Forbidden pseudo comments (default `\"#EC *`)." },
        OptionDoc { name: "pragmas", description: "Forbidden pragmas, such as `##NO_TEXT`." },
        OptionDoc {
            name: "ignore_global_class_definition",
            description: "Skip the definition of a global class.",
        },
        OptionDoc { name: "ignore_global_interface", description: "Skip a global interface." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenPseudoAndPragma {
    pub pseudo: Vec<String>,
    pub pragmas: Vec<String>,
    pub ignore_global_class_definition: bool,
    pub ignore_global_interface: bool,
}

impl Default for ForbiddenPseudoAndPragma {
    fn default() -> ForbiddenPseudoAndPragma {
        ForbiddenPseudoAndPragma {
            pseudo: vec!["\"#EC *".to_string()],
            pragmas: Vec::new(),
            ignore_global_class_definition: false,
            ignore_global_interface: false,
        }
    }
}

fn is_public(stmt: Option<SyntaxNode>) -> bool {
    stmt.and_then(Statement::cast).is_some_and(|s| {
        s.tokens().iter().any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("PUBLIC"))
    })
}

impl ForbiddenPseudoAndPragma {
    /// The ranges of the global class definition and interface to skip.
    fn skipped(&self, file: &SourceFile) -> Vec<Span> {
        file.syntax()
            .descendants()
            .filter(|b| {
                let first = || b.children().find(|n| n.kind().is_statement());
                match b.kind() {
                    K::ClassDefinitionBlock => self.ignore_global_class_definition && is_public(first()),
                    K::InterfaceBlock => self.ignore_global_interface && is_public(first()),
                    _ => false,
                }
            })
            .map(|b| node_span(&b))
            .collect()
    }
}

impl Rule for ForbiddenPseudoAndPragma {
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
        if self.pseudo.is_empty() && self.pragmas.is_empty() {
            return;
        }
        let skipped = self.skipped(file);
        let skip = |span: Span| skipped.iter().any(|s| s.start <= span.start && span.end <= s.end);
        let mut out: Vec<(Span, &str)> = Vec::new();
        if !self.pragmas.is_empty() {
            for stmt in file.statements() {
                for p in &self.pragmas {
                    let found = stmt.pragmas().into_iter().find(|t| t.text().eq_ignore_ascii_case(p));
                    if let Some(t) = found {
                        let span = token_span(&t);
                        if !skip(span) {
                            out.push((span, "Forbidden pragma"));
                        }
                    }
                }
            }
        }
        if !self.pseudo.is_empty() {
            for comment in file.comments() {
                let text = comment.text().to_uppercase();
                let span = token_span(&comment);
                if !skip(span) && self.pseudo.iter().any(|p| text.contains(&p.to_uppercase())) {
                    out.push((span, "Forbidden pseudo comment"));
                }
            }
        }
        for (span, message) in out {
            cx.report_with_fix(span, message, Fix::safe("Remove", vec![TextEdit::delete(span)]));
        }
    }
}

declare_rule!(ForbiddenPseudoAndPragma);
