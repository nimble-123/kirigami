//! `in_statement_indentation`: the lines after the first line of a
//! statement are indented.

use crate::util::{global_class, is_exception_class};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "in_statement_indentation",
    title: "In-statement indentation",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks alignment within statements which span multiple lines. Lines after the \
                  first line should be indented once (2 spaces); for block statements like IF \
                  and LOOP, they are indented twice (4 spaces), to set them apart from the block.",
    bad_example: "IF 1 = 1 AND\n  2 = 2.\n  WRITE 'hello' &&\n  'world'.\nENDIF.",
    good_example: "IF 1 = 1 AND\n    2 = 2.\n  WRITE 'hello' &&\n    'world'.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "block_statements", description: "Additional indent for the first statement of blocks (default 2)." },
        OptionDoc { name: "ignore_exceptions", description: "Ignore global exception classes (default on)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InStatementIndentation {
    #[serde(alias = "blockStatements")]
    pub block_statements: usize,
    #[serde(alias = "ignoreExceptions")]
    pub ignore_exceptions: bool,
}

impl Default for InStatementIndentation {
    fn default() -> InStatementIndentation {
        InStatementIndentation {
            block_statements: 2,
            ignore_exceptions: true,
        }
    }
}

/// Whether the statement opens a block that abaplint indents twice.
fn opens_block(stmt: &Statement) -> bool {
    let node = stmt.syntax();
    let second = || {
        stmt.tokens()
            .get(1)
            .map(|t| t.text().to_ascii_uppercase())
            .unwrap_or_default()
    };
    match node.kind() {
        K::IfStmt
        | K::WhileStmt
        | K::ModuleStmt
        | K::FunctionStmt
        | K::DoStmt
        | K::CatchStmt
        | K::CaseStmt
        | K::WhenStmt
        | K::CleanupStmt
        | K::FormStmt
        | K::ElseStmt
        | K::ElseIfStmt
        | K::MethodStmt => true,
        K::AtStmt => !matches!(second().as_str(), "FIRST" | "LAST"),
        K::LoopStmt => second() == "AT",
        K::SelectStmt => node
            .parent()
            .is_some_and(|p| p.kind() == K::SelectBlock && p.first_child().as_ref() == Some(node)),
        _ => false,
    }
}

/// The tokens of a statement as abaplint sees them: the chain head's, its
/// own, and the `,` or `.` that ends it.
fn tokens(stmt: &Statement) -> Vec<SyntaxToken> {
    let mut out = stmt.tokens();
    let node = stmt.syntax();
    let end = node
        .last_token()
        .filter(|t| t.kind() == K::Period)
        .or_else(|| {
            let mut next = node.next_sibling_or_token();
            while let Some(e) = next {
                match e.as_token() {
                    Some(t) if t.kind().is_trivia() => next = e.next_sibling_or_token(),
                    Some(t) if matches!(t.kind(), K::Comma | K::Period) => return Some(t.clone()),
                    _ => return None,
                }
            }
            None
        });
    out.extend(end);
    out
}

impl Rule for InStatementIndentation {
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
        if cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            match global_class(cx) {
                None => return,
                Some(def) if self.ignore_exceptions && is_exception_class(cx.registry, def) => return,
                Some(_) => {}
            }
        }
        let lines = &cx.file.lines;
        let mut out = Vec::new();
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            if matches!(stmt.syntax().kind(), K::ChainStmt | K::UnknownStmt | K::ExecSqlStmt) {
                continue;
            }
            let tokens = tokens(&stmt);
            let Some(first) = tokens.first() else { continue };
            let begin = lines.position(first.text_range().start().into());
            let mut expected = begin.column as usize + 2;
            if opens_block(&stmt) {
                expected += self.block_statements;
            }
            // abaplint reports the first line that is indented too little;
            // the fix indents every such line, so that one run fixes all
            let mut finding: Option<(Span, Vec<TextEdit>)> = None;
            let mut last_line = begin.line;
            for t in &tokens {
                let at = lines.position(t.text_range().start().into());
                if at.line == last_line {
                    continue;
                }
                last_line = at.line;
                if (at.column as usize) < expected {
                    let start: u32 = t.text_range().start().into();
                    let line_start = start - (at.column - 1);
                    let edit = TextEdit::replace(Span::new(line_start, start), " ".repeat(expected - 1));
                    match &mut finding {
                        Some((_, edits)) => edits.push(edit),
                        None => finding = Some((Span::new(start, t.text_range().end().into()), vec![edit])),
                    }
                }
            }
            out.extend(finding);
        }
        for (span, edits) in out {
            cx.report_with_fix(span, "Fix in-statement indentation", Fix::safe("Fix the indentation", edits));
        }
    }
}

declare_rule!(InStatementIndentation);
