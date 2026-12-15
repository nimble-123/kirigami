//! `avoid_use`: statements to avoid (macros, `STATICS`, `DEFAULT KEY`,
//! break-points, test seams, `DESCRIBE TABLE … LINES`, `EXPORT TO MEMORY`
//! and `TO DATABASE`).

use crate::util::{
    concat_tokens, delete_statement, direct_keyword, element_text, next_comment, node_span,
    operands, statement_span, token_span,
};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "avoid_use",
    title: "Avoid use of certain statements",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports macro definitions, `STATICS`, `WITH DEFAULT KEY` (pseudo comment \
                  `DEFAULT_KEY` allows it), `BREAK-POINT` and `BREAK`, test seams (pseudo comment \
                  `TEST_SEAM_USAGE` allows them), `DESCRIBE TABLE … LINES` (use `lines( )`), \
                  `EXPORT … TO MEMORY` and `EXPORT … TO DATABASE`.",
    bad_example: "DEFINE _hello.\n  WRITE 'hello'.\nEND-OF-DEFINITION.\nSTATICS count TYPE i.\nBREAK-POINT.\nDESCRIBE TABLE items LINES count.",
    good_example: "count = lines( items ).\nTYPES ty_items TYPE STANDARD TABLE OF i WITH EMPTY KEY.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "skip_quick_fix", description: "Offer no fixes." },
        OptionDoc { name: "define", description: "Report macro definitions." },
        OptionDoc { name: "statics", description: "Report STATICS." },
        OptionDoc { name: "default_key", description: "Report WITH DEFAULT KEY." },
        OptionDoc { name: "break", description: "Report BREAK-POINT and BREAK." },
        OptionDoc { name: "test_seams", description: "Report TEST-SEAM." },
        OptionDoc { name: "describe_lines", description: "Report DESCRIBE TABLE … LINES." },
        OptionDoc { name: "export_to_memory", description: "Report EXPORT … TO MEMORY." },
        OptionDoc { name: "export_to_database", description: "Report EXPORT … TO DATABASE." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AvoidUse {
    pub skip_quick_fix: bool,
    pub define: bool,
    pub statics: bool,
    pub default_key: bool,
    pub r#break: bool,
    pub test_seams: bool,
    pub describe_lines: bool,
    pub export_to_memory: bool,
    pub export_to_database: bool,
}

impl Default for AvoidUse {
    fn default() -> AvoidUse {
        AvoidUse {
            skip_quick_fix: false,
            define: true,
            statics: true,
            default_key: true,
            r#break: true,
            test_seams: true,
            describe_lines: true,
            export_to_memory: true,
            export_to_database: true,
        }
    }
}

fn next_comment_has(stmt: &Statement, text: &str) -> bool {
    next_comment(stmt).is_some_and(|c| c.text().contains(text))
}

impl AvoidUse {
    fn describe_lines_fix(&self, stmt: &Statement, cx: &Context<'_>) -> Option<Fix> {
        if self.skip_quick_fix {
            return None;
        }
        let ops = operands(stmt);
        let [source, target] = ops.as_slice() else { return None };
        let text = cx.text();
        let insert = format!(
            "{} = lines( {} ).",
            element_text(text, target),
            element_text(text, source)
        );
        let span = statement_span(stmt);
        Some(Fix::safe(
            "Use lines( )",
            vec![TextEdit::replace(span_with_period(stmt, span), insert)],
        ))
    }
}

fn span_with_period(stmt: &Statement, span: abap_syntax::Span) -> abap_syntax::Span {
    match stmt.period() {
        Some(p) => abap_syntax::Span::new(span.start, token_span(&p).end),
        None => span,
    }
}

impl Rule for AvoidUse {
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
        let mut statics_block = false;
        for stmt in file.statements() {
            let kind = stmt.kind();
            let mut message = None;
            let mut fix = None;
            match kind {
                K::DefineStmt if self.define => message = Some("DEFINE"),
                K::DescribeStmt if self.describe_lines => {
                    // as abaplint: DESCRIBE TABLE <source> LINES <target>,
                    // each operand one part however many tokens it has
                    let parts: Vec<String> = stmt
                        .head()
                        .into_iter()
                        .flat_map(|h| h.children_with_tokens().collect::<Vec<_>>())
                        .chain(stmt.syntax().children_with_tokens())
                        .filter(|e| {
                            !e.kind().is_trivia()
                                && !e.kind().is_comment()
                                && !matches!(e.kind(), K::Period | K::Comma | K::Colon | K::Pragma)
                        })
                        .map(|e| e.to_string().trim().to_ascii_uppercase())
                        .collect();
                    let lines = parts.len() == 5 && parts[1] == "TABLE" && parts[3] == "LINES";
                    if lines {
                        message = Some("DESCRIBE LINES, use lines() instead");
                        fix = self.describe_lines_fix(&stmt, cx);
                    }
                }
                K::StaticsStmt if self.statics => {
                    let decl = stmt.syntax().children().find_map(Declaration::cast);
                    if decl.as_ref().is_some_and(Declaration::is_begin) {
                        statics_block = true;
                        message = Some("STATICS");
                    } else if decl.as_ref().is_some_and(Declaration::is_end) {
                        statics_block = false;
                    } else if !statics_block {
                        message = Some("STATICS");
                    }
                }
                K::ExportStmt => {
                    let words = concat_tokens(&stmt);
                    if self.export_to_memory && words.contains("TO MEMORY ") {
                        message = Some("EXPORT TO MEMORY");
                    } else if self.export_to_database && words.contains("TO DATABASE ") {
                        message = Some("EXPORT TO DATABASE");
                    }
                }
                K::TestSeamStmt if self.test_seams => {
                    if next_comment_has(&stmt, "EC TEST_SEAM_USAGE") {
                        continue;
                    }
                    message = Some("TEST-SEAM");
                }
                K::BreakPointStmt | K::BreakStmt if self.r#break => {
                    message = Some("BREAK/BREAK-POINT");
                    if !self.skip_quick_fix {
                        let span = node_span(stmt.syntax());
                        fix = Some(Fix::safe(
                            "Remove break-point",
                            vec![delete_statement(cx.text(), span)],
                        ));
                    }
                }
                _ => {}
            }
            if let Some(m) = message {
                let span = statement_span(&stmt);
                let message = format!("Avoid use of {m}");
                match fix {
                    Some(f) => cx.report_with_fix(span, message, f),
                    None => cx.report(span, message),
                }
            }
            if self.default_key && matches!(kind, K::DataStmt | K::TypesStmt) {
                let default = stmt
                    .syntax()
                    .descendants()
                    .filter(|n| n.kind() == K::TableKey)
                    .find_map(|k| direct_keyword(&k, "DEFAULT"));
                if let Some(token) = default {
                    if next_comment_has(&stmt, "EC DEFAULT_KEY") {
                        continue;
                    }
                    cx.report(token_span(&token), "Avoid use of DEFAULT KEY");
                }
            }
        }
    }
}

declare_rule!(AvoidUse);
