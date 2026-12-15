//! `indentation`: statements indented by two spaces per block level.
//!
//! The expected indentation follows abaplint's pretty printer statement by
//! statement, including its quirks: several statements on one line may be
//! indented freely (and do not change the level), only the first part of a
//! chained statement is checked, and `TRY` indents its body by four.

use crate::util::{global_class, green_tokens, has_syntax_errors, is_exception_class};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "indentation",
    title: "Indentation",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks the indentation of statements: two spaces per block level, \
                  `WHEN` and the sections one level deeper than `CASE` and `CLASS`, the \
                  body of `TRY` four spaces deeper. Statements that share a line with \
                  another are not checked.",
    bad_example: "CLASS lcl DEFINITION.\nPRIVATE SECTION.\nMETHODS constructor.\nENDCLASS.",
    good_example: "CLASS lcl DEFINITION.\n  PRIVATE SECTION.\n    METHODS constructor.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "ignore_exceptions",
            description: "Do not check exception classes.",
        },
        OptionDoc {
            name: "align_try_catch",
            description: "CATCH and CLEANUP are aligned with TRY, the body two spaces deeper.",
        },
        OptionDoc {
            name: "selection_screen_block_indentation",
            description: "Indent between SELECTION-SCREEN BEGIN OF … and END OF ….",
        },
        OptionDoc {
            name: "global_class_skip_first",
            description: "The contents of a global class are not indented.",
        },
        OptionDoc {
            name: "ignore_global_class_definition",
            description: "Do not check the definition of a global class.",
        },
        OptionDoc {
            name: "ignore_global_interface",
            description: "Do not check a global interface.",
        },
        OptionDoc {
            name: "max_issues_per_file",
            description: "Report at most this many findings per file (below 1: 10).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Indentation {
    pub ignore_exceptions: bool,
    pub align_try_catch: bool,
    pub selection_screen_block_indentation: bool,
    pub global_class_skip_first: bool,
    pub ignore_global_class_definition: bool,
    pub ignore_global_interface: bool,
    pub max_issues_per_file: i64,
}

impl Default for Indentation {
    fn default() -> Indentation {
        Indentation {
            ignore_exceptions: true,
            align_try_catch: false,
            selection_screen_block_indentation: false,
            global_class_skip_first: false,
            ignore_global_class_definition: false,
            ignore_global_interface: false,
            max_issues_per_file: 10,
        }
    }
}

/// One entry of abaplint's statement list.
enum Item {
    /// A comment, a statement without indentation of its own (`INCLUDE
    /// TYPE`, an empty statement) or opaque content (macro body, native
    /// SQL): never checked.
    Free { last_row: u32, comment: bool },
    Stmt(Statement),
}

/// The statements, comments and opaque parts in abaplint's order: a
/// statement when its end is reached, a comment where it stands.
fn items(file: &SourceFile) -> Vec<Item> {
    let mut keyed: Vec<(u32, Item)> = Vec::new();
    green_tokens(file.syntax(), |t| {
        if t.kind.is_comment() {
            keyed.push((t.start, Item::Free { last_row: t.start, comment: true }));
        } else if t.kind == K::Opaque && !t.text.trim().is_empty() {
            let end = t.start + t.text.trim_end().len() as u32;
            keyed.push((t.start, Item::Free { last_row: end, comment: false }));
        }
    });
    let mut walk = file.syntax().preorder();
    while let Some(event) = walk.next() {
        let rowan::WalkEvent::Enter(n) = event else { continue };
        if n.kind() == K::ChainStmt {
            continue;
        }
        if let Some(stmt) = Statement::cast(n.clone()) {
            walk.skip_subtree();
            // where abaplint ends the statement: its period or comma,
            // before comments that the node holds
            let end = last_token(&n).map_or(n.text_range().end(), |t| t.text_range().end());
            keyed.push((end.into(), Item::Stmt(stmt)));
        }
    }
    keyed.sort_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, i)| i).collect()
}

fn is_keyword(t: &SyntaxToken, word: &str) -> bool {
    t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word)
}

/// `PUBLIC` in a class or interface definition that is not `CREATE PUBLIC`.
fn is_global(stmt: &Statement) -> bool {
    let tokens = stmt.tokens();
    tokens.iter().enumerate().any(|(i, t)| {
        is_keyword(t, "PUBLIC") && !(i > 0 && is_keyword(&tokens[i - 1], "CREATE"))
    })
}

/// The class name of `CLASS x DEFINITION` or `CLASS x IMPLEMENTATION`.
fn class_name(stmt: &Statement) -> Option<String> {
    stmt.tokens().get(1).map(|t| t.text().to_ascii_uppercase())
}

/// The last token of a statement without trailing comments.
fn last_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    let start = node.text_range().start();
    let mut t = node.last_token()?;
    while t.kind().is_trivia() || t.kind().is_comment() {
        t = t.prev_token().filter(|p| p.text_range().start() >= start)?;
    }
    Some(t)
}

struct Lines<'t> {
    text: &'t str,
    starts: Vec<u32>,
}

impl<'t> Lines<'t> {
    fn new(text: &'t str) -> Lines<'t> {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i as u32 + 1),
        );
        Lines { text, starts }
    }

    fn row(&self, offset: u32) -> u32 {
        (self.starts.partition_point(|s| *s <= offset) - 1) as u32
    }

    /// The line start and the 1-based column (in characters) of an offset.
    fn column(&self, offset: u32) -> (u32, f64) {
        let start = self.starts[self.row(offset) as usize];
        let col = self.text[start as usize..offset as usize].chars().count() + 1;
        (start, col as f64)
    }
}

impl Indentation {
    fn screen(&self, stmt: &Statement, words: &[&str]) -> bool {
        if !self.selection_screen_block_indentation || stmt.kind() != K::SelectionScreenStmt {
            return false;
        }
        let text = stmt
            .tokens()
            .iter()
            .map(|t| t.text().to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join(" ");
        words.iter().any(|w| text.contains(w))
    }
}

/// The stack of block levels; an empty stack gives NaN as in abaplint.
#[derive(Default)]
struct Stack(Vec<f64>);

impl Stack {
    fn peek(&self) -> f64 {
        self.0.last().copied().unwrap_or(f64::NAN)
    }
    fn pop(&mut self) -> f64 {
        self.0.pop().unwrap_or(f64::NAN)
    }
}

impl Rule for Indentation {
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
        let registry = cx.registry;
        if let Some(object) = registry.object_of(cx.file.id)
            && registry.object(object).object_type == "CLAS"
        {
            match global_class(cx) {
                None => return,
                Some(def) if self.ignore_exceptions && is_exception_class(registry, def) => return,
                Some(_) => {}
            }
        }
        let max = if self.max_issues_per_file < 1 { 10 } else { self.max_issues_per_file as usize };
        let text = cx.text();
        let lines = Lines::new(text);
        let init = 1.0;
        let mut indent: f64 = init;
        let mut stack = Stack::default();
        let mut parent_is_event = false;
        let mut global_classes: Vec<String> = Vec::new();
        // The last item for the "same line" test: its last row and whether
        // it is a comment.
        let mut previous: Option<(u32, bool)> = None;
        // The last statement that reached the check, for chains.
        let mut previous_checked: Option<Option<SyntaxNode>> = None;
        let mut skip = false;
        let mut out: Vec<(Span, usize, u32)> = Vec::new();

        for item in items(file) {
            let stmt = match item {
                Item::Free { last_row, comment } => {
                    previous = Some((lines.row(last_row), comment));
                    previous_checked = Some(None);
                    continue;
                }
                Item::Stmt(s) => s,
            };
            let k = stmt.kind();
            let Some(first) = stmt.first_token() else { continue };
            let first_start: u32 = first.text_range().start().into();
            let last_row = last_token(stmt.syntax())
                .map_or(lines.row(first_start), |t| lines.row(t.text_range().start().into()));

            if matches!(k, K::IncludeTypeStmt | K::EmptyStmt) {
                previous = Some((last_row, false));
                previous_checked = Some(None);
                continue;
            }

            // before the statement
            let end_kinds = matches!(
                k,
                K::EndIfStmt
                    | K::EndWhileStmt
                    | K::EndModuleStmt
                    | K::EndSelectStmt
                    | K::EndMethodStmt
                    | K::EndChainStmt
                    | K::EndAtStmt
                    | K::ElseStmt
                    | K::EndExecStmt
                    | K::EndOfDefinitionStmt
                    | K::EndLoopStmt
                    | K::EndTestInjectionStmt
                    | K::EndTestSeamStmt
                    | K::EndFormStmt
                    | K::EndCatchStmt
                    | K::ElseIfStmt
                    | K::EndFunctionStmt
                    | K::EndInterfaceStmt
                    | K::EndDoStmt
            ) || self.screen(&stmt, &["END OF SCREEN", "END OF BLOCK", "END OF LINE"]);
            if end_kinds {
                indent -= 2.0;
            } else if matches!(
                k,
                K::StartOfSelectionStmt
                    | K::AtSelectionScreenStmt
                    | K::AtLineSelectionStmt
                    | K::InitializationStmt
                    | K::AtUserCommandStmt
                    | K::ProcessStmt
                    | K::TopOfPageStmt
                    | K::EndOfPageStmt
                    | K::GetNodeStmt
                    | K::EndOfSelectionStmt
                    | K::LoadOfProgramStmt
            ) {
                indent = init;
                parent_is_event = true;
            } else if matches!(
                k,
                K::FormStmt | K::ModuleStmt | K::ClassImplementationStmt | K::ClassDefinitionStmt
            ) || (k == K::IncludeStmt && parent_is_event)
            {
                indent = init;
                parent_is_event = false;
            } else if matches!(k, K::CleanupStmt | K::CatchStmt) {
                indent = stack.peek() - 2.0;
            } else if matches!(
                k,
                K::PublicSectionStmt
                    | K::ProtectedSectionStmt
                    | K::PrivateSectionStmt
                    | K::WhenTypeStmt
                    | K::WhenOthersStmt
                    | K::WhenStmt
            ) {
                indent = stack.peek();
            } else if k == K::EndTryStmt {
                indent = stack.pop() - if self.align_try_catch { 2.0 } else { 4.0 };
            } else if matches!(k, K::EndClassStmt | K::EndCaseStmt) {
                indent = stack.pop() - 2.0;
                // Math.max(NaN, 1) is NaN
                if !indent.is_nan() {
                    indent = indent.max(init);
                }
            }

            let same_line = previous
                .is_some_and(|(row, comment)| !comment && row == lines.row(first_start));
            let expected = if same_line { -1.0 } else { indent };

            if !same_line {
                // after the statement
                let select_loop = k == K::SelectStmt
                    && stmt.block().is_some_and(|b| b.kind() == K::SelectBlock);
                if select_loop
                    || matches!(
                        k,
                        K::IfStmt
                            | K::WhileStmt
                            | K::ModuleStmt
                            | K::FunctionStmt
                            | K::InterfaceStmt
                            | K::DoStmt
                            | K::AtStmt
                            | K::ExecSqlStmt
                            | K::CatchStmt
                            | K::ProcessStmt
                            | K::DefineStmt
                            | K::WhenStmt
                            | K::WhenTypeStmt
                            | K::WhenOthersStmt
                            | K::CleanupStmt
                            | K::LoopStmt
                            | K::LoopAtScreenStmt
                            | K::CatchSystemExceptionsStmt
                            | K::FormStmt
                            | K::ElseStmt
                            | K::ElseIfStmt
                            | K::MethodStmt
                            | K::FlowChainStmt
                            | K::TestInjectionStmt
                            | K::TestSeamStmt
                            | K::StartOfSelectionStmt
                            | K::GetNodeStmt
                            | K::AtSelectionScreenStmt
                            | K::AtLineSelectionStmt
                            | K::LoadOfProgramStmt
                            | K::InitializationStmt
                            | K::AtUserCommandStmt
                            | K::TopOfPageStmt
                            | K::EndOfPageStmt
                            | K::EndOfSelectionStmt
                            | K::PublicSectionStmt
                            | K::ProtectedSectionStmt
                            | K::PrivateSectionStmt
                    )
                    || self.screen(
                        &stmt,
                        &["BEGIN OF SCREEN", "BEGIN OF TABBED BLOCK", "BEGIN OF BLOCK", "BEGIN OF LINE"],
                    )
                {
                    indent += 2.0;
                } else if k == K::TryStmt {
                    indent += if self.align_try_catch { 2.0 } else { 4.0 };
                    stack.0.push(indent);
                } else if matches!(
                    k,
                    K::ClassDefinitionStmt | K::CaseStmt | K::CaseTypeStmt | K::ClassImplementationStmt
                ) {
                    let mut skip_first = false;
                    if self.global_class_skip_first {
                        if k == K::ClassDefinitionStmt && is_global(&stmt) {
                            global_classes.extend(class_name(&stmt));
                            skip_first = true;
                        } else if k == K::ClassImplementationStmt
                            && class_name(&stmt).is_some_and(|n| global_classes.contains(&n))
                        {
                            skip_first = true;
                        }
                    }
                    indent += if skip_first { 0.0 } else { 2.0 };
                    stack.0.push(indent);
                }
            }
            previous = Some((last_row, false));

            // the check
            if self.ignore_global_class_definition {
                if k == K::ClassDefinitionStmt && is_global(&stmt) {
                    skip = true;
                    continue;
                } else if skip && k == K::EndClassStmt {
                    skip = false;
                    continue;
                } else if skip {
                    continue;
                }
            }
            if self.ignore_global_interface {
                if k == K::InterfaceStmt && is_global(&stmt) {
                    skip = true;
                    continue;
                } else if skip && k == K::EndInterfaceStmt {
                    skip = false;
                    continue;
                } else if skip {
                    continue;
                }
            }
            let chain = stmt.chain().map(|c| c.syntax().clone());
            if chain.is_some()
                && previous_checked
                    .as_ref()
                    .is_some_and(|p| p.is_some() && *p == chain)
            {
                continue;
            }
            let (line_start, col) = lines.column(first_start);
            if expected > 0.0 && expected != col {
                let spaces = (expected - 1.0) as usize;
                out.push((Span::new(line_start, first_start), spaces, first_start));
            }
            previous_checked = Some(chain);
        }

        // Only `max` findings are reported, as in abaplint; their fix
        // corrects every line, so that `kirigami fix` is done in one run
        // however many lines are off.
        let all: Vec<TextEdit> = out
            .iter()
            .map(|(span, spaces, _)| TextEdit::replace(*span, " ".repeat(*spaces)))
            .collect();
        for &(span, spaces, start) in out.iter().take(max) {
            let fix = if out.len() > 1 {
                Fix::safe("Fix the indentation of the file", all.clone())
            } else {
                Fix::safe(
                    format!("Indent by {spaces} spaces"),
                    vec![TextEdit::replace(span, " ".repeat(spaces))],
                )
            };
            cx.report_with_fix(
                Span::new(start, start),
                format!("Indentation problem, expected {spaces} spaces"),
                fix,
            );
        }
    }
}

declare_rule!(Indentation);
