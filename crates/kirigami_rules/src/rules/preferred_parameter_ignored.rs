//! `preferred_parameter_ignored`: `PREFERRED PARAMETER` next to a mandatory
//! importing parameter.

use crate::util::{concat_node, statement_span};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "preferred_parameter_ignored",
    title: "PREFERRED PARAMETER is ignored",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "`PREFERRED PARAMETER` names the parameter a positional call fills. That only \
                  matters when every importing parameter may be left out, so the compiler \
                  ignores the addition while one is neither `OPTIONAL` nor has a `DEFAULT`. \
                  The fix declares the mandatory importing parameters `OPTIONAL`, as the \
                  compiler asks; every call that compiles today keeps compiling.",
    bad_example: "METHODS meth\n  IMPORTING\n    val   TYPE string\n    other TYPE i OPTIONAL\n      PREFERRED PARAMETER val.",
    good_example: "METHODS meth\n  IMPORTING\n    val   TYPE string OPTIONAL\n    other TYPE i OPTIONAL\n      PREFERRED PARAMETER val.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreferredParameterIgnored {}

impl Rule for PreferredParameterIgnored {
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
        let mut out = Vec::new();
        for stmt in file.statements() {
            if !matches!(stmt.kind(), K::MethodsStmt | K::ClassMethodsStmt) {
                continue;
            }
            let mut importing = false;
            let mut preferred = false;
            let mut prev_preferred = false;
            let mut mandatory = Vec::new();
            for e in stmt.syntax().children_with_tokens() {
                match e {
                    rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                        let word = t.text().to_ascii_uppercase();
                        if importing && prev_preferred && word == "PARAMETER" {
                            preferred = true;
                        }
                        prev_preferred = word == "PREFERRED";
                        match word.as_str() {
                            "IMPORTING" => importing = true,
                            "EXPORTING" | "CHANGING" | "RETURNING" | "RAISING" | "EXCEPTIONS" => {
                                importing = false
                            }
                            _ => {}
                        }
                    }
                    rowan::NodeOrToken::Node(n) if importing && n.kind() == K::Parameter => {
                        prev_preferred = false;
                        let concat = concat_node(&n).to_uppercase();
                        if !concat.ends_with(" OPTIONAL") && !concat.contains(" DEFAULT ") {
                            mandatory.push(n);
                        }
                    }
                    e if !e.kind().is_trivia() => prev_preferred = false,
                    _ => {}
                }
            }
            if !preferred || mandatory.is_empty() {
                continue;
            }
            let name = mandatory[0]
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Ident)
                .map_or_else(|| concat_node(&mandatory[0]), |t| t.text().to_string());
            let edits = mandatory
                .iter()
                .filter_map(|p| p.last_token())
                .map(|t| {
                    let end = u32::from(t.text_range().end());
                    TextEdit::insert(end, " OPTIONAL")
                })
                .collect();
            out.push((
                statement_span(&stmt),
                format!("PREFERRED PARAMETER is ignored while {name} is not optional"),
                edits,
            ));
        }
        for (span, message, edits) in out {
            cx.report_with_fix(span, message, Fix::safe("Declare the parameters OPTIONAL", edits));
        }
    }
}

declare_rule!(PreferredParameterIgnored);
