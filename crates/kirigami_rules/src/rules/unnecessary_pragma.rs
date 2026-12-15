//! `unnecessary_pragma`: pragmas and pseudo comments without effect.

use crate::util::{StreamItem, concat_tokens, statement_span, statement_stream, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unnecessary_pragma",
    title: "Unnecessary pragma",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Finds pragmas that can be removed: `NO_HANDLER` with a handler, `NEEDED` \
                  without a definition, `NO_TEXT` without texts, `SUBRC_OK` where `sy-subrc` \
                  is checked,. `NO_HANDLER` in macros is not \
                  checked.",
    bad_example: "TRY.\n    ...\n  CATCH zcx_abapgit_exception ##NO_HANDLER.\n    RETURN. \" it has a handler\nENDTRY.\nMESSAGE w125(zbar) WITH c_foo INTO message ##NEEDED ##NO_TEXT.\nSELECT SINGLE * FROM tadir INTO @DATA(sdfs) ##SUBRC_OK.\nIF sy-subrc <> 0.\nENDIF.",
    good_example: "TRY.\n    ...\n  CATCH zcx_abapgit_exception.\n    RETURN.\nENDTRY.\nMESSAGE w125(zbar) WITH c_foo INTO message.\nSELECT SINGLE * FROM tadir INTO @DATA(sdfs).\nIF sy-subrc <> 0.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_no_text_global",
        description: "Allow `NO_TEXT` in global class and interface definitions, which SE24 \
                      sometimes adds where it is not needed.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryPragma {
    pub allow_no_text_global: bool,
}

enum Item {
    Comment(String),
    Statement(Statement),
}

fn pragma(stmt: &Statement, name: &str) -> Option<Span> {
    stmt.pragmas().iter().find(|t| t.text().eq_ignore_ascii_case(name)).map(token_span)
}

impl Rule for UnnecessaryPragma {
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
        let items: Vec<Item> = statement_stream(file.syntax())
            .into_iter()
            .filter_map(|i| match i {
                StreamItem::Comment(t) => Some(Item::Comment(t.text().to_uppercase())),
                StreamItem::Statement(n) => Statement::cast(n).map(Item::Statement),
            })
            .collect();
        let mut out: Vec<(Span, &str, bool)> = Vec::new();
        let mut no_handler = false;
        let mut global = false;
        for (i, item) in items.iter().enumerate() {
            let Item::Statement(stmt) = item else { continue };
            let next = items.get(i + 1);
            match stmt.kind() {
                K::EndTryStmt => no_handler = false,
                K::ClassDefinitionStmt | K::InterfaceStmt => {
                    let public = stmt
                        .syntax()
                        .children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("PUBLIC"));
                    if public {
                        global = true;
                    }
                }
                K::EndClassStmt | K::EndInterfaceStmt => global = false,
                K::CatchStmt if no_handler => no_handler = contains_no_handler(stmt, next),
                _ if no_handler => {
                    out.push((statement_span(stmt), "NO_HANDLER pragma or pseudo comment can be removed", false));
                    no_handler = false;
                }
                _ => no_handler = contains_no_handler(stmt, next),
            }
            if !(self.allow_no_text_global && global)
                && let Some(p) = pragma(stmt, "##NO_TEXT")
            {
                let text = stmt.tokens().iter().any(|t| {
                    matches!(
                        t.kind(),
                        K::CharLiteral | K::StringLiteral | K::TemplateFull | K::TemplateHead
                    )
                });
                if !text {
                    out.push((p, "There is no text, NO_TEXT can be removed", true));
                }
            }
            if let Some(p) = pragma(stmt, "##NEEDED") {
                let definition = matches!(
                    stmt.kind(),
                    K::ParametersStmt
                        | K::DataStmt
                        | K::ClassDataStmt
                        | K::TypesStmt
                        | K::FormStmt
                        | K::TablesStmt
                        | K::ConstantsStmt
                        | K::MethodStmt
                        | K::MethodsStmt
                        | K::ClassMethodsStmt
                ) || stmt.syntax().descendants().any(|n| n.kind() == K::InlineDecl)
                    || stmt.head().is_some_and(|h| h.descendants().any(|n| n.kind() == K::InlineDecl));
                if !definition {
                    out.push((p, "There is no data definition, NEEDED can be removed", true));
                }
            }
            if !global && let Some(p) = pragma(stmt, "##SUBRC_OK") {
                let concat = match next {
                    Some(Item::Statement(s)) => concat_tokens(s).to_uppercase(),
                    Some(Item::Comment(c)) => c.clone(),
                    None => String::new(),
                };
                if concat.contains(" SY-SUBRC") {
                    out.push((p, "SUBRC_OK can be removed as sy-subrc is checked", true));
                }
            }
        }
        for (span, message, fix) in out {
            if fix {
                cx.report_with_fix(span, message, Fix::safe("Remove the pragma", vec![TextEdit::delete(span)]));
            } else {
                cx.report(span, message);
            }
        }
    }
}

fn contains_no_handler(stmt: &Statement, next: Option<&Item>) -> bool {
    if pragma(stmt, "##NO_HANDLER").is_some() {
        return true;
    }
    matches!(next, Some(Item::Comment(c)) if c.contains("#EC NO_HANDLER"))
}

declare_rule!(UnnecessaryPragma);
