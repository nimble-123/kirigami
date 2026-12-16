//! `forbidden_void_type`: configured void types.

use crate::util::{node_span, token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::exprtype::place_of;
use kirigami_semantic::types::Type;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "forbidden_void_type",
    title: "Forbidden Void Types",
    group: Group::Other,
    tags: &[],
    severity: Severity::Error,
    description: "Reports uses of void types (types, tables, classes and interfaces outside the \
                  project and the error namespace) whose name matches one of the regular \
                  expressions in `check` (case-insensitive). Inspiration: BOOLEAN, BOOLE_D, CHAR01, \
                  CHAR1, CHAR10, DATS, TIMS, DATUM, FLAG, INT4, NUMC3, SAP_BOOL, TEXT25, X255, XFELD.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "check",
        description: "The forbidden void types as regular expressions.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenVoidType {
    pub check: Vec<String>,
}

impl Rule for ForbiddenVoidType {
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
        let checks: Vec<_> = self
            .check
            .iter()
            .filter_map(|c| RegexBuilder::new(c).case_insensitive(true).build().ok())
            .collect();
        if checks.is_empty() {
            return;
        }
        let forbidden = |name: &str| checks.iter().any(|c| c.is_match(name));
        let found = with_file_typer(cx, file, |ft| {
            let typer = ft.typer;
            let void_class = |name: &str| typer.class(name).is_none() && !typer.ddic.in_error_namespace(name);
            let mut out: Vec<(Span, String)> = Vec::new();
            for node in file.syntax().descendants() {
                match node.kind() {
                    K::TypeName => {
                        let text = node.text().to_string();
                        let text = text.trim();
                        if text.is_empty() || text == "#" {
                            continue;
                        }
                        if let Some((class, _)) = text.split_once("=>") {
                            if void_class(class) && forbidden(class) {
                                out.push((node_span(&node), format!("Forbidden void type: {class}")));
                            }
                            continue;
                        }
                        let base = text.split('-').next().unwrap_or(text);
                        let void = matches!(typer.type_name(&base.to_ascii_uppercase(), &place_of(&node)), Type::Void(_));
                        if void && forbidden(base) {
                            out.push((node_span(&node), format!("Forbidden void type: {base}")));
                        }
                    }
                    K::PathExpr => {
                        let mut tokens = node
                            .children_with_tokens()
                            .filter(|e| !e.kind().is_trivia())
                            .filter_map(|e| e.into_token());
                        let (Some(first), Some(sep)) = (tokens.next(), tokens.next()) else { continue };
                        if sep.text() == "=>" && void_class(first.text()) && forbidden(first.text()) {
                            out.push((token_span(&first), format!("Forbidden void type: {}", first.text())));
                        }
                    }
                    _ => {}
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(ForbiddenVoidType);
