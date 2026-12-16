//! Nesting of statements into blocks, clauses and bodies.
//!
//! ```text
//! IfBlock
//!   IfStmt
//!   Body          statements of the IF branch
//!   ElseIfClause
//!     ElseIfStmt
//!     Body
//!   ElseClause
//!     ElseStmt
//!     Body
//!   EndIfStmt
//! ```

use super::SyntaxKind as K;
use super::matcher::Tok;
use crate::SyntaxError;
use crate::event::Event;
use abap_syntax::Span;
use abap_syntax::abap::TokenKind as L;

enum Role {
    Open(K),
    Middle(&'static [K], K),
    Close(&'static [K]),
}

fn role(kind: K, is_loop: bool) -> Option<Role> {
    use Role::*;
    Some(match kind {
        K::IfStmt => Open(K::IfBlock),
        K::ElseIfStmt => Middle(&[K::IfBlock], K::ElseIfClause),
        K::ElseStmt => Middle(&[K::IfBlock], K::ElseClause),
        K::EndIfStmt => Close(&[K::IfBlock]),
        K::CaseStmt | K::CaseTypeStmt => Open(K::CaseBlock),
        K::WhenStmt | K::WhenOthersStmt | K::WhenTypeStmt => Middle(&[K::CaseBlock], K::WhenClause),
        K::EndCaseStmt => Close(&[K::CaseBlock]),
        K::DoStmt => Open(K::DoBlock),
        K::EndDoStmt => Close(&[K::DoBlock]),
        K::WhileStmt => Open(K::WhileBlock),
        K::EndWhileStmt => Close(&[K::WhileBlock]),
        K::LoopStmt | K::LoopAtScreenStmt | K::FlowLoopStmt => Open(K::LoopBlock),
        K::FlowChainStmt => Open(K::FlowChainBlock),
        K::EndChainStmt => Close(&[K::FlowChainBlock]),
        K::EndLoopStmt => Close(&[K::LoopBlock]),
        K::TryStmt => Open(K::TryBlock),
        K::CatchStmt => Middle(&[K::TryBlock], K::CatchClause),
        K::CleanupStmt => Middle(&[K::TryBlock], K::CleanupClause),
        K::EndTryStmt => Close(&[K::TryBlock]),
        K::CatchSystemExceptionsStmt => Open(K::CatchSystemExceptionsBlock),
        K::EndCatchStmt => Close(&[K::CatchSystemExceptionsBlock]),
        K::AtStmt => Open(K::AtBlock),
        K::EndAtStmt => Close(&[K::AtBlock]),
        K::OnChangeStmt => Open(K::OnChangeBlock),
        K::EndOnStmt => Close(&[K::OnChangeBlock]),
        K::ProvideStmt => Open(K::ProvideBlock),
        K::EndProvideStmt => Close(&[K::ProvideBlock]),
        K::SelectStmt if is_loop => Open(K::SelectBlock),
        K::EndSelectStmt => Close(&[K::SelectBlock]),
        K::WithStmt if is_loop => Open(K::WithBlock),
        K::EndWithStmt => Close(&[K::WithBlock]),
        K::ExecSqlStmt => Open(K::ExecSqlBlock),
        K::EndExecStmt => Close(&[K::ExecSqlBlock]),
        K::TestSeamStmt => Open(K::TestSeamBlock),
        K::EndTestSeamStmt => Close(&[K::TestSeamBlock]),
        K::TestInjectionStmt => Open(K::TestInjectionBlock),
        K::EndTestInjectionStmt => Close(&[K::TestInjectionBlock]),
        K::EnhancementSectionStmt => Open(K::EnhancementSectionBlock),
        K::EndEnhancementSectionStmt => Close(&[K::EnhancementSectionBlock]),
        K::EnhancementStmt => Open(K::EnhancementBlock),
        K::EndEnhancementStmt => Close(&[K::EnhancementBlock]),
        K::DefineStmt => Open(K::DefineBlock),
        K::EndOfDefinitionStmt => Close(&[K::DefineBlock]),
        K::ClassDefinitionStmt => Open(K::ClassDefinitionBlock),
        K::ClassImplementationStmt => Open(K::ClassImplementationBlock),
        K::PublicSectionStmt | K::ProtectedSectionStmt | K::PrivateSectionStmt => {
            Middle(&[K::ClassDefinitionBlock], K::SectionClause)
        }
        K::EndClassStmt => Close(&[K::ClassDefinitionBlock, K::ClassImplementationBlock]),
        K::InterfaceStmt => Open(K::InterfaceBlock),
        K::EndInterfaceStmt => Close(&[K::InterfaceBlock]),
        K::MethodStmt => Open(K::MethodBlock),
        K::EndMethodStmt => Close(&[K::MethodBlock]),
        K::FormStmt => Open(K::FormBlock),
        K::EndFormStmt => Close(&[K::FormBlock]),
        K::FunctionStmt => Open(K::FunctionBlock),
        K::EndFunctionStmt => Close(&[K::FunctionBlock]),
        K::ModuleStmt => Open(K::ModuleBlock),
        K::EndModuleStmt => Close(&[K::ModuleBlock]),
        _ => return None,
    })
}

/// The statement that closes a block, for error messages.
fn closer(block: K) -> &'static str {
    match block {
        K::IfBlock => "ENDIF",
        K::CaseBlock => "ENDCASE",
        K::DoBlock => "ENDDO",
        K::WhileBlock => "ENDWHILE",
        K::LoopBlock => "ENDLOOP",
        K::TryBlock => "ENDTRY",
        K::CatchSystemExceptionsBlock => "ENDCATCH",
        K::AtBlock => "ENDAT",
        K::OnChangeBlock => "ENDON",
        K::ProvideBlock => "ENDPROVIDE",
        K::SelectBlock => "ENDSELECT",
        K::WithBlock => "ENDWITH",
        K::ExecSqlBlock => "ENDEXEC",
        K::TestSeamBlock => "END-TEST-SEAM",
        K::TestInjectionBlock => "END-TEST-INJECTION",
        K::EnhancementSectionBlock => "END-ENHANCEMENT-SECTION",
        K::EnhancementBlock => "ENDENHANCEMENT",
        K::DefineBlock => "END-OF-DEFINITION",
        K::FlowChainBlock => "ENDCHAIN",
        K::ClassDefinitionBlock | K::ClassImplementationBlock => "ENDCLASS",
        K::InterfaceBlock => "ENDINTERFACE",
        K::MethodBlock => "ENDMETHOD",
        K::FormBlock => "ENDFORM",
        K::FunctionBlock => "ENDFUNCTION",
        K::ModuleBlock => "ENDMODULE",
        _ => "the end of the block",
    }
}

struct Open {
    block: K,
    clause: bool,
    span: Span,
}

#[derive(Default)]
pub(crate) struct Blocks {
    stack: Vec<Open>,
}

impl Blocks {
    /// A statement that takes no part in block structure (a chain).
    pub fn leaf(&mut self, stmt: Vec<Event>, out: &mut Vec<Event>) {
        out.extend(stmt);
    }

    pub fn statement(
        &mut self,
        kind: K,
        is_loop: bool,
        span: Span,
        stmt: Vec<Event>,
        out: &mut Vec<Event>,
        errors: &mut Vec<SyntaxError>,
    ) {
        match role(kind, is_loop) {
            None => out.extend(stmt),
            Some(Role::Open(block)) => {
                out.push(Event::Start(block as u16));
                out.extend(stmt);
                out.push(Event::Start(K::Body as u16));
                self.stack.push(Open {
                    block,
                    clause: false,
                    span,
                });
            }
            Some(Role::Middle(blocks, clause)) => {
                if !self.unwind_to(blocks, out, errors) {
                    errors.push(SyntaxError::new(
                        format!("{} is not inside {}", word(kind), opener(blocks[0])),
                        span,
                    ));
                    out.extend(stmt);
                    return;
                }
                let Some(top) = self.stack.last_mut() else {
                    return;
                };
                out.push(Event::Finish); // body
                if top.clause {
                    out.push(Event::Finish);
                }
                top.clause = true;
                out.push(Event::Start(clause as u16));
                out.extend(stmt);
                out.push(Event::Start(K::Body as u16));
            }
            Some(Role::Close(blocks)) => {
                if !self.unwind_to(blocks, out, errors) {
                    errors.push(SyntaxError::new(
                        format!("{} without {}", word(kind), opener(blocks[0])),
                        span,
                    ));
                    out.extend(stmt);
                    return;
                }
                if let Some(top) = self.stack.pop() {
                    out.push(Event::Finish); // body
                    if top.clause {
                        out.push(Event::Finish);
                    }
                    out.extend(stmt);
                    out.push(Event::Finish); // block
                }
            }
        }
    }

    /// Closes open blocks above the innermost block of one of the `kinds`,
    /// reporting each as unclosed. Returns false (and closes nothing) if no
    /// such block is open.
    fn unwind_to(
        &mut self,
        kinds: &[K],
        out: &mut Vec<Event>,
        errors: &mut Vec<SyntaxError>,
    ) -> bool {
        let Some(at) = self.stack.iter().rposition(|o| kinds.contains(&o.block)) else {
            return false;
        };
        while self.stack.len() > at + 1 {
            self.close_unfinished(out, errors);
        }
        true
    }

    fn close_unfinished(&mut self, out: &mut Vec<Event>, errors: &mut Vec<SyntaxError>) {
        if let Some(top) = self.stack.pop() {
            errors.push(SyntaxError::new(
                format!("missing {}", closer(top.block)),
                top.span,
            ));
            out.push(Event::Finish);
            if top.clause {
                out.push(Event::Finish);
            }
            out.push(Event::Finish);
        }
    }

    /// Closes every block that is still open at the end of the source.
    pub fn finish_all(&mut self, out: &mut Vec<Event>, errors: &mut Vec<SyntaxError>) {
        while !self.stack.is_empty() {
            self.close_unfinished(out, errors);
        }
    }
}

fn word(kind: K) -> String {
    let s = format!("{kind:?}");
    s.strip_suffix("Stmt").unwrap_or(&s).to_ascii_uppercase()
}

fn opener(block: K) -> String {
    let s = format!("{block:?}");
    s.strip_suffix("Block").unwrap_or(&s).to_ascii_uppercase()
}

/// Whether a `SELECT` (or `WITH`) statement opens a loop that ends with
/// `ENDSELECT` (`ENDWITH`): not `SINGLE`, not into a table (unless in
/// packages), and not only aggregate functions without `GROUP BY`.
pub(crate) fn is_loop_select(kind: K, text: &str, toks: &[Tok]) -> bool {
    if !matches!(kind, K::SelectStmt | K::WithStmt) {
        return false;
    }
    let mut depth = 0u32;
    let mut words: Vec<(usize, &str)> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            L::LParen => depth += 1,
            L::RParen => depth = depth.saturating_sub(1),
            L::Word if depth == 0 => words.push((i, t.span.text(text))),
            _ => {}
        }
    }
    let is = |k: usize, w: &str| words.get(k).is_some_and(|x| x.1.eq_ignore_ascii_case(w));
    let has = |w: &str| words.iter().any(|x| x.1.eq_ignore_ascii_case(w));
    // Main SELECT: for WITH, the last SELECT at depth 0.
    let select = words
        .iter()
        .rposition(|x| x.1.eq_ignore_ascii_case("SELECT"))
        .unwrap_or(0);
    if is(select + 1, "SINGLE") {
        return false;
    }
    let mut into_table = false;
    for k in 0..words.len() {
        if is(k, "INTO") || is(k, "APPENDING") {
            let mut j = k + 1;
            if is(j, "CORRESPONDING") {
                j += 3;
            }
            if is(j, "TABLE") {
                into_table = true;
            }
        }
    }
    if into_table && !(has("PACKAGE") && has("SIZE")) {
        return false;
    }
    if !has("GROUP") && only_aggregates(text, toks, select) {
        return false;
    }
    true
}

/// Whether the field list after the `SELECT` at word index `select` holds
/// only aggregate functions.
fn only_aggregates(text: &str, toks: &[Tok], _select: usize) -> bool {
    let start = toks
        .iter()
        .rposition(|t| t.span.text(text).eq_ignore_ascii_case("SELECT"))
        .unwrap_or(0);
    // Field list: after SELECT up to FROM, or after FIELDS up to the next
    // clause.
    let fields_at = toks
        .iter()
        .position(|t| t.span.text(text).eq_ignore_ascii_case("FIELDS"))
        .map_or(start + 1, |i| i + 1);
    let mut depth = 0u32;
    let mut any = false;
    let mut i = fields_at;
    while i < toks.len() {
        let t = toks[i];
        let w = t.span.text(text);
        match t.kind {
            L::LParen => depth += 1,
            L::RParen => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            L::Comma => {}
            L::Word => {
                let upper = w.to_ascii_uppercase();
                if matches!(
                    upper.as_str(),
                    "FROM" | "INTO" | "WHERE" | "APPENDING" | "UP" | "ORDER" | "HAVING"
                ) {
                    break;
                }
                if matches!(upper.as_str(), "DISTINCT") {
                    i += 1;
                    continue;
                }
                if upper == "AS" {
                    i += 2;
                    continue;
                }
                let call = toks
                    .get(i + 1)
                    .is_some_and(|n| n.kind == L::LParen && n.glued);
                let agg = matches!(
                    upper.as_str(),
                    "COUNT"
                        | "SUM"
                        | "MIN"
                        | "MAX"
                        | "AVG"
                        | "MEDIAN"
                        | "STDDEV"
                        | "VAR"
                        | "CORR"
                        | "CORR_SPEARMAN"
                        | "STRING_AGG"
                        | "PRODUCT"
                        | "ALLOW_PRECISION_LOSS"
                );
                if !(agg && call) {
                    return false;
                }
                any = true;
            }
            _ => return false,
        }
        i += 1;
    }
    any
}
