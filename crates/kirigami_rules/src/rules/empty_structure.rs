//! `empty_structure`: blocks without content.

use crate::util::{concat_tokens, first_token_span, has_syntax_errors, next_comment};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Block, Clause, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "empty_structure",
    title: "Find empty blocks",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports blocks without statements: `IF`, `ELSEIF`, `ELSE`, `CASE`, `WHEN`, \
                  `LOOP`, `WHILE`, `DO`, `SELECT` loops, `AT`, `TRY` and, if enabled, `CATCH`. \
                  An empty `LOOP` followed by a check of `sy-subrc` is allowed.",
    bad_example: "IF foo = bar.\nENDIF.\nDO 2 TIMES.\nENDDO.",
    good_example: "LOOP AT itab WHERE qty = 0 OR date > sy-datum.\nENDLOOP.\nresult = xsdbool( sy-subrc = 0 ).",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "loop", description: "Check LOOP blocks." },
        OptionDoc {
            name: "loop_allow_if_subrc",
            description: "Allow an empty LOOP if the statement after it reads sy-subrc.",
        },
        OptionDoc { name: "if", description: "Check IF, ELSEIF and ELSE blocks." },
        OptionDoc { name: "while", description: "Check WHILE blocks." },
        OptionDoc { name: "case", description: "Check CASE blocks." },
        OptionDoc { name: "select", description: "Check SELECT loops." },
        OptionDoc { name: "do", description: "Check DO blocks." },
        OptionDoc { name: "at", description: "Check AT blocks." },
        OptionDoc { name: "try", description: "Check TRY blocks." },
        OptionDoc { name: "when", description: "Check WHEN blocks." },
        OptionDoc {
            name: "catch",
            description: "Check CATCH blocks, unless the CATCH has ##NO_HANDLER or \"#EC NO_HANDLER.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EmptyStructure {
    pub r#loop: bool,
    pub loop_allow_if_subrc: bool,
    pub r#if: bool,
    pub r#while: bool,
    pub case: bool,
    pub select: bool,
    pub r#do: bool,
    pub at: bool,
    pub r#try: bool,
    pub when: bool,
    pub catch: bool,
}

impl Default for EmptyStructure {
    fn default() -> EmptyStructure {
        EmptyStructure {
            r#loop: true,
            loop_allow_if_subrc: true,
            r#if: true,
            r#while: true,
            case: true,
            select: true,
            r#do: true,
            at: true,
            r#try: true,
            when: true,
            catch: false,
        }
    }
}

/// Whether a body holds no statement.
fn empty(body: Option<SyntaxNode>) -> bool {
    body.is_none_or(|b| b.children().all(|n| n.kind() == K::EmptyStmt))
}

/// The statement after `stmt` in the file, a comment counted as one.
fn next_reads_subrc(stmt: &Statement) -> bool {
    if let Some(c) = next_comment(stmt) {
        return c.text().to_ascii_uppercase().contains("SY-SUBRC");
    }
    let last = stmt.period().or_else(|| stmt.syntax().last_token());
    let mut t = last.and_then(|t| t.next_token());
    while let Some(tok) = t.clone().filter(|t| t.kind().is_trivia()) {
        t = tok.next_token();
    }
    let Some(next) = t.and_then(|t| t.parent_ancestors().find_map(Statement::cast)) else {
        return false;
    };
    concat_tokens(&next).to_ascii_uppercase().contains("SY-SUBRC")
}

impl EmptyStructure {
    fn block_name(&self, block: &Block) -> Option<&'static str> {
        let opener = block.opener()?;
        Some(match block.kind() {
            K::WhileBlock if self.r#while => "While",
            K::CaseBlock if self.case && opener.kind() == K::CaseStmt => "Case",
            K::SelectBlock if self.select => "Select",
            K::DoBlock if self.r#do => "Do",
            K::AtBlock if self.at && opener.kind() == K::AtStmt => {
                match opener.tokens().get(1).map(|t| t.text().to_ascii_uppercase()) {
                    Some(w) if w == "FIRST" => "AtFirst",
                    Some(w) if w == "LAST" => "AtLast",
                    _ => "At",
                }
            }
            _ => return None,
        })
    }
}

impl Rule for EmptyStructure {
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
        if has_syntax_errors(cx) {
            return;
        }
        let report = |cx: &mut Context<'_>, opener: &Statement, name: &str| {
            cx.report(first_token_span(opener), format!("Empty block, add code: {name}"));
        };
        for block in file.blocks() {
            let Some(opener) = block.opener() else { continue };
            if let Some(name) = self.block_name(&block) {
                if empty(block.body()) && block.clauses().next().is_none() {
                    report(cx, &opener, name);
                }
                continue;
            }
            match block.kind() {
                K::TryBlock if self.r#try && empty(block.body()) => report(cx, &opener, "Try"),
                K::LoopBlock
                    if self.r#loop
                        && opener.kind() == K::LoopStmt
                        && opener.tokens().len() > 1
                        && empty(block.body()) =>
                {
                    let allowed = self.r#loop_allow_if_subrc
                        && block.closer().is_some_and(|c| next_reads_subrc(&c));
                    if !allowed {
                        report(cx, &opener, "Loop");
                    }
                }
                K::IfBlock if self.r#if && empty(block.body()) => report(cx, &opener, "If"),
                _ => {}
            }
        }
        for clause in file
            .syntax()
            .descendants()
            .filter(|n| n.kind().is_clause())
            .filter_map(Clause::cast)
        {
            let Some(opener) = clause.opener() else { continue };
            let name = match clause.kind() {
                K::ElseClause if self.r#if => "Else",
                K::ElseIfClause if self.r#if => "ElseIf",
                K::WhenClause if self.when && opener.kind() != K::WhenTypeStmt => "When",
                K::CatchClause if self.catch => {
                    if !empty(clause.body()) || no_handler(&opener) {
                        continue;
                    }
                    "Catch"
                }
                _ => continue,
            };
            if empty(clause.body()) {
                report(cx, &opener, name);
            }
        }
    }
}

fn no_handler(catch: &Statement) -> bool {
    if catch
        .pragmas()
        .iter()
        .any(|p| p.text().eq_ignore_ascii_case("##NO_HANDLER"))
    {
        return true;
    }
    let Some(comment) = crate::util::trailing_comment(catch) else {
        return false;
    };
    comment
        .text()
        .to_ascii_uppercase()
        .split_whitespace()
        .collect::<String>()
        .contains("\"#ECNO_HANDLER")
}

declare_rule!(EmptyStructure);
