//! `suspicious_loop`: `WHILE` loops whose condition the loop body never
//! changes.

use crate::flow::{Procedure, object_supported, plain_move};
use crate::rules::single_use_expression_temp::{Checker, builtin_call, tokens_of};
use crate::util::{node_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::place_of;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "suspicious_loop",
    title: "Suspicious loop",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Option unchanged_condition: reports a `WHILE` loop when its body cannot change \
                  the condition after the first iteration; the loop then runs zero times, once or \
                  forever. The condition may read local variables, constants, built-in functions \
                  such as `lines( )`, and attributes and parameters without `->`. Each local \
                  variable in it is either not written in the body, or only written by `var = \
                  source.` directly in the body, where the source is the same in every iteration. \
                  Attributes and parameters in the condition must not be written in the body. When \
                  the condition or a source reads data that is not local, the body must not call \
                  methods, functions or forms (except instance methods via local reference \
                  variables) and must not write via field symbols or `->*`. Not reported: \
                  conditions with system fields, field symbols, `->` or method calls, local \
                  variables whose address is taken, bodies with `EXIT`, `RETURN`, `RAISE`, \
                  `MESSAGE`, `LEAVE`, `SUBMIT`, `STOP` or `REJECT`, and, when the condition \
                  variables are written, bodies with `CONTINUE` or `CHECK`. Objects with syntax \
                  errors and procedures with dynamic code, `INCLUDE`, test seams, enhancements or \
                  native SQL are skipped.",
    bad_example: "DATA(lo_x) = previous.\nWHILE lo_x IS BOUND.\n  result = result && lo_x->get_text( ).\n  lo_x = previous->previous.\nENDWHILE.",
    good_example: "DATA(lo_x) = previous.\nWHILE lo_x IS BOUND.\n  result = result && lo_x->get_text( ).\n  lo_x = lo_x->previous.\nENDWHILE.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "unchanged_condition",
        description: "Report `WHILE` loops whose condition the body never changes.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SuspiciousLoop {
    pub unchanged_condition: bool,
}

impl Default for SuspiciousLoop {
    fn default() -> Self {
        SuspiciousLoop {
            unchanged_condition: true,
        }
    }
}

/// Data a condition or source reads.
#[derive(Default)]
struct Reads {
    /// Local variables (indexes into the procedure's locals).
    locals: Vec<usize>,
    /// Attributes, parameters and other non-local data, in upper case.
    others: Vec<String>,
    /// Local reference variables followed by `->`.
    receivers: Vec<usize>,
}

fn is_loop(kind: K) -> bool {
    matches!(
        kind,
        K::DoBlock | K::WhileBlock | K::LoopBlock | K::ProvideBlock | K::SelectBlock | K::WithBlock
    )
}

fn leaving(kind: K) -> bool {
    matches!(
        kind,
        K::ReturnStmt
            | K::RaiseExceptionStmt
            | K::RaiseStmt
            | K::MessageStmt
            | K::LeaveStmt
            | K::SubmitStmt
            | K::StopStmt
            | K::RejectStmt
    )
}

/// The statements in the loop body that leave the loop or go on with its
/// next iteration.
fn loop_control(node: &SyntaxNode, nested: bool, out: &mut Vec<SyntaxNode>) {
    for child in node.children() {
        if child.kind().is_statement() {
            if leaving(child.kind())
                || (!nested && matches!(child.kind(), K::ExitStmt | K::ContinueStmt | K::CheckStmt))
            {
                out.push(child);
            }
        } else {
            loop_control(&child, nested || is_loop(child.kind()), out);
        }
    }
}

/// The target is one field: its token.
fn single_target(target: &SyntaxNode) -> Option<SyntaxToken> {
    let tokens = tokens_of(target);
    match tokens.as_slice() {
        [t] if target.kind() == K::PathExpr && t.kind() == K::Ident => Some(t.clone()),
        _ => None,
    }
}

impl Checker<'_, '_, '_> {
    /// The data a condition or source reads, `None` if it reads anything
    /// that can change unseen.
    fn reads(&self, node: &SyntaxNode) -> Option<Reads> {
        let paths: Vec<SyntaxNode> = std::iter::once(node.clone())
            .chain(node.descendants().skip(1))
            .filter(|n| n.kind() == K::PathExpr)
            .collect();
        if node.descendants().any(|n| {
            n.kind() == K::ConstructorExpr && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"))
        }) {
            return None;
        }
        let mut out = Reads::default();
        for path in &paths {
            let tokens = tokens_of(path);
            if tokens.iter().any(|t| t.text().starts_with('<'))
                || tokens.windows(2).any(|w| w[0].text() == "->" && w[1].text() == "*")
            {
                return None;
            }
            if let Some(args) = path.children().find(|c| c.kind() == K::ArgList) {
                if !builtin_call(path, &args) {
                    return None;
                }
                continue;
            }
            // the first field and the attributes after -> and =>
            let mut fields: Vec<(SyntaxToken, Option<String>)> = Vec::new();
            if let Some(first) = tokens.first().filter(|t| t.kind() == K::Ident) {
                let class_prefix = tokens.get(1).is_some_and(|t| t.text() == "=>");
                if !class_prefix {
                    fields.push((first.clone(), None));
                }
            }
            for w in tokens.windows(3) {
                if (w[1].text() == "->" || w[1].text() == "=>") && w[2].kind() == K::Ident {
                    let class = (w[1].text() == "=>").then(|| w[0].text().to_string());
                    fields.push((w[2].clone(), class.or(Some(String::new()))));
                }
            }
            // offset and length operands: `a+off(len)`
            let mut operands: Vec<SyntaxToken> = tokens
                .windows(2)
                .filter(|w| w[0].text() == "+" && w[1].kind() == K::Ident)
                .map(|w| w[1].clone())
                .collect();
            for o in path.children().filter(|c| c.kind() == K::OffsetLength) {
                operands.extend(tokens_of(&o).into_iter().filter(|t| {
                    t.text().chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                }));
            }
            for token in operands {
                let local = self.local_of(&token).or_else(|| {
                    self.p.locals.iter().position(|v| v.decl.name.eq_ignore_ascii_case(token.text()))
                });
                match local {
                    Some(l) if self.p.locals[l].escapes() => return None,
                    Some(l) => {
                        if !out.locals.contains(&l) {
                            out.locals.push(l);
                        }
                    }
                    None => fields.push((token, None)),
                }
            }
            for (token, after) in fields {
                let class = after.as_deref().filter(|c| !c.is_empty());
                if self.immutable(&token, class) {
                    continue;
                }
                let name = token.text().trim_start_matches('!').to_ascii_uppercase();
                if after.is_none() {
                    if let Some(local) = self.local_of(&token) {
                        if self.p.locals[local].escapes() {
                            return None;
                        }
                        if !out.locals.contains(&local) {
                            out.locals.push(local);
                        }
                        let i = tokens.iter().position(|t| t == &token)?;
                        if tokens.get(i + 1).is_some_and(|t| t.text() == "->") {
                            out.receivers.push(local);
                        }
                        continue;
                    }
                    if name == "SY" || name == "SYST" {
                        return None;
                    }
                    self.ft.typer.variable_type(&name, &place_of(path))?;
                }
                if !out.others.contains(&name) {
                    out.others.push(name);
                }
            }
        }
        Some(out)
    }

    fn targets(&self, index: usize) -> Vec<SyntaxNode> {
        let node = &self.p.statements[index].node;
        let Some(stmt) = Statement::cast(node.clone()) else { return Vec::new() };
        let mut targets = crate::util::write_targets(&stmt);
        targets.extend(crate::flow::statement_targets(node));
        targets
    }

    /// A non-local data object is written between the statements.
    fn written_in(&self, name: &str, from: usize, to: usize) -> bool {
        (from + 1..to).any(|i| {
            self.targets(i).iter().any(|t| {
                let tokens = tokens_of(t);
                let first = tokens.first().is_some_and(|f| {
                    f.text().trim_start_matches('!').eq_ignore_ascii_case(name) && self.local_of(f).is_none()
                });
                first
                    || tokens
                        .windows(2)
                        .any(|w| (w[0].text() == "->" || w[0].text() == "=>") && w[1].text().eq_ignore_ascii_case(name))
            })
        })
    }

    /// Written in the loop body, or declared inline in it.
    fn changed_in(&self, local: usize, from: usize, to: usize) -> bool {
        let v = &self.p.locals[local];
        v.writes().any(|w| w.statement > from && w.statement < to)
            || (v.inline && v.declaration > from && v.declaration < to)
    }

    /// The method name token is preceded by `local->`, a local reference
    /// variable that is not one of the receivers.
    fn local_receiver(&self, tokens: &[SyntaxToken], name: &SyntaxToken, receivers: &[usize]) -> bool {
        let Some(i) = tokens.iter().position(|t| t == name) else { return false };
        if i < 2 || tokens[i - 1].text() != "->" {
            return false;
        }
        self.local_of(&tokens[i - 2]).is_some_and(|l| !receivers.contains(&l))
    }

    /// The loop body may change attributes and other non-local data.
    fn may_change_other_data(&self, from: usize, to: usize, receivers: &[usize]) -> bool {
        for index in from + 1..to {
            let node = &self.p.statements[index].node;
            let all = tokens_of(node);
            if all.windows(2).any(|w| w[0].text() == "->" && w[1].text() == "*")
                || self
                    .targets(index)
                    .iter()
                    .any(|t| tokens_of(t).first().is_some_and(|f| f.text().starts_with('<')))
            {
                return true;
            }
            if self.call_free(node) {
                continue;
            }
            let calling = matches!(
                node.kind(),
                K::CallStmt
                    | K::CallMethodStmt
                    | K::AssignmentStmt
                    | K::MoveStmt
                    | K::IfStmt
                    | K::ElseIfStmt
                    | K::CaseStmt
                    | K::WhenStmt
                    | K::AppendStmt
                    | K::InsertInternalStmt
                    | K::ConcatenateStmt
            );
            if !calling
                || node.descendants().any(|n| {
                    n.kind() == K::ConstructorExpr
                        && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"))
                })
            {
                return true;
            }
            if node.kind() == K::CallMethodStmt {
                let Some(path) = node.children().find(|c| c.kind() == K::PathExpr) else { return true };
                let Some(last) = tokens_of(&path).last().cloned() else { return true };
                if !self.local_receiver(&all, &last, receivers) {
                    return true;
                }
            }
            for path in node.descendants().filter(|n| n.kind() == K::PathExpr) {
                let Some(args) = path.children().find(|c| c.kind() == K::ArgList) else { continue };
                if builtin_call(&path, &args) {
                    continue;
                }
                // the method name: the token before the argument list
                let name = path
                    .children_with_tokens()
                    .filter(|e| !e.kind().is_trivia())
                    .take_while(|e| e.as_node() != Some(&args))
                    .last()
                    .and_then(|e| e.into_token());
                match name {
                    Some(n) if self.local_receiver(&all, &n, receivers) => {}
                    _ => return true,
                }
            }
        }
        false
    }

    /// `var = source.` directly in the loop body, with the same value in
    /// every iteration.
    fn same_value_write(&self, index: usize, token: &SyntaxToken, body: &SyntaxNode, from: usize, to: usize) -> bool {
        let s = &self.p.statements[index];
        let Some((target, op, source)) = plain_move(&s.node) else { return false };
        if op != "=" || single_target(&target).as_ref() != Some(token) || s.block.as_ref() != Some(body) || !s.simple {
            return false;
        }
        let Some(reads) = self.reads(&source) else { return false };
        if reads.locals.iter().any(|&l| self.changed_in(l, from, to))
            || reads.others.iter().any(|o| self.written_in(o, from, to))
        {
            return false;
        }
        reads.others.is_empty() || !self.may_change_other_data(from, to, &reads.receivers)
    }

    fn unchanged_condition(&self, text: &str, block: &SyntaxNode) -> Option<(Span, String)> {
        let statement = block.children().find(|n| n.kind() == K::WhileStmt)?;
        let end = block.children().find(|n| n.kind() == K::EndWhileStmt)?;
        let mut conds = statement.children().filter(|n| !n.kind().is_trivia());
        let cond = conds.next()?;
        if conds.next().is_some()
            || cond.kind() == K::Error
            || statement.descendants_with_tokens().any(|e| {
                e.as_token()
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("VARY") || t.text() == "->")
            })
        {
            return None;
        }
        let reads = self.reads(&cond)?;
        if reads.locals.len() + reads.others.len() == 0 {
            return None;
        }
        let from = self.p.index_of(&statement)?;
        let to = self.p.index_of(&end)?;
        let body = block.children().find(|n| n.kind() == K::Body);
        let mut control = Vec::new();
        if let Some(b) = &body {
            loop_control(b, false, &mut control);
        }
        let mut continues = false;
        for c in &control {
            if matches!(c.kind(), K::ContinueStmt | K::CheckStmt) {
                continues = true;
            } else {
                return None;
            }
        }
        if reads.others.iter().any(|o| self.written_in(o, from, to))
            || (!reads.others.is_empty() && self.may_change_other_data(from, to, &[]))
        {
            return None;
        }
        let mut written: Option<String> = None;
        for &l in &reads.locals {
            for w in self.p.locals[l].writes() {
                if w.statement <= from || w.statement >= to {
                    continue;
                }
                match &body {
                    Some(b) if !continues && self.same_value_write(w.statement, &w.token, b, from, to) => {}
                    _ => return None,
                }
                written = Some(self.name(text, l));
            }
        }
        let names: Vec<String> = reads
            .locals
            .iter()
            .map(|&l| self.name(text, l))
            .chain(reads.others.iter().map(|o| o.to_ascii_lowercase()))
            .collect();
        let names = names.join(", ");
        let message = match written {
            None => format!(
                "WHILE condition never changes, the loop body does not write {names}, the loop runs zero times or forever"
            ),
            Some(w) => format!(
                "WHILE condition does not change after the first iteration, the loop body sets {w} to the same value in every iteration, the loop runs once or forever"
            ),
        };
        Some((node_span(&statement), message))
    }

    fn name(&self, text: &str, local: usize) -> String {
        let span = self.p.locals[local].decl.span;
        text[span.start as usize..span.end as usize].to_string()
    }
}

impl Rule for SuspiciousLoop {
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
        if !self.unchanged_condition {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        if info.symbols.decls.is_empty() || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut out = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                let checker = Checker { p: &p, ft, info };
                for block in p.block.descendants().filter(|n| n.kind() == K::WhileBlock) {
                    out.extend(checker.unchanged_condition(text, &block));
                }
            }
            out
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(SuspiciousLoop);
