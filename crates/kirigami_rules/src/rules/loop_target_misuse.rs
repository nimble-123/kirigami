//! `loop_target_misuse`: `LOOP` and `READ TABLE` targets used wrongly.

use crate::util::{statement_span, write_targets};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "loop_target_misuse",
    title: "LOOP and READ TABLE targets used wrongly",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "`nested_loop`: a `LOOP` inside a `LOOP` with the same target, when the outer \
                  body uses the target after the inner `ENDLOOP`. `into_field_symbol`: `LOOP AT \
                  ... INTO <fs>` or `READ TABLE ... INTO <fs>` where the local field symbol is \
                  only bound by `ASSIGNING`, so the statement overwrites a table row. \
                  `used_after_loop`: the field symbol of `LOOP AT ... ASSIGNING` used after \
                  `ENDLOOP`, or of `READ TABLE ... ASSIGNING` used after the `sy-subrc` check \
                  outside its branch. `reassigned_in_loop`: `ASSIGN`, `UNASSIGN` or another \
                  `ASSIGNING` of the field symbol of a running `LOOP AT ... ASSIGNING`.",
    bad_example: "LOOP AT lt_a ASSIGNING <ls_a> WHERE id = lv_id.\n  EXIT.\nENDLOOP.\n<ls_a>-flag = abap_true.",
    good_example: "LOOP AT lt_a ASSIGNING <ls_a> WHERE id = lv_id.\n  EXIT.\nENDLOOP.\nIF sy-subrc = 0.\n  <ls_a>-flag = abap_true.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "nested_loop", description: "Report nested loops with the same target (default true)." },
        OptionDoc { name: "into_field_symbol", description: "Report `INTO <fs>` where `ASSIGNING` was meant (default true)." },
        OptionDoc { name: "used_after_loop", description: "Report field symbols used after the loop or the check (default true)." },
        OptionDoc { name: "reassigned_in_loop", description: "Report rebinding the field symbol of a running loop (default true)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoopTargetMisuse {
    pub nested_loop: bool,
    pub into_field_symbol: bool,
    pub used_after_loop: bool,
    pub reassigned_in_loop: bool,
}

impl Default for LoopTargetMisuse {
    fn default() -> Self {
        LoopTargetMisuse {
            nested_loop: true,
            into_field_symbol: true,
            used_after_loop: true,
            reassigned_in_loop: true,
        }
    }
}

fn is_boundary(stmt: &Statement) -> bool {
    matches!(
        stmt.kind(),
        K::MethodStmt
            | K::FormStmt
            | K::FunctionStmt
            | K::ModuleStmt
            | K::EndMethodStmt
            | K::EndFormStmt
            | K::EndFunctionStmt
            | K::EndModuleStmt
    )
}

fn is_starter(stmt: &Statement) -> bool {
    matches!(stmt.kind(), K::MethodStmt | K::FormStmt | K::FunctionStmt | K::ModuleStmt)
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

fn is_word(e: &SyntaxElement, word: &str) -> bool {
    e.as_token()
        .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

fn all_tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

/// `LOOP AT` (not `LOOP AT SCREEN`, not the extract loop `LOOP.`).
fn is_loop(stmt: &Statement) -> bool {
    stmt.kind() == K::LoopStmt && significant(stmt.syntax()).iter().any(|e| is_word(e, "AT"))
}

fn is_other_loop(stmt: &Statement) -> bool {
    stmt.kind() == K::LoopAtScreenStmt || (stmt.kind() == K::LoopStmt && !is_loop(stmt))
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Into,
    Assigning,
}

/// The direct target of a `LOOP` or `READ TABLE`: after `INTO`, `REFERENCE
/// INTO` or `ASSIGNING`.
fn direct_target(stmt: &Statement) -> Option<(Target, SyntaxNode)> {
    let parts = significant(stmt.syntax());
    for (i, e) in parts.iter().enumerate() {
        let kind = if is_word(e, "INTO") {
            Target::Into
        } else if is_word(e, "ASSIGNING") {
            Target::Assigning
        } else {
            continue;
        };
        if let Some(node) = parts.get(i + 1).and_then(|n| n.as_node()) {
            return Some((kind, node.clone()));
        }
    }
    None
}

/// The upper-case name of a plain variable or field symbol target, also
/// declared inline.
fn target_name(node: &SyntaxNode) -> Option<String> {
    if node.kind() == K::InlineDecl {
        return all_tokens(node)
            .into_iter()
            .find(|t| t.kind() == K::Ident)
            .map(|t| t.text().to_uppercase());
    }
    let tokens = all_tokens(node);
    match tokens.as_slice() {
        [one] => Some(one.text().to_uppercase()),
        _ => None,
    }
}

/// The field-symbol targets: after any `ASSIGNING`, after `TO` of `ASSIGN`.
fn fs_targets(stmt: &Statement) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut after = false;
    for e in stmt.syntax().descendants_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if !t.kind().is_trivia() => {
                let to = t.text().eq_ignore_ascii_case("TO")
                    && stmt.kind() == K::AssignStmt
                    && t.parent().is_some_and(|p| &p == stmt.syntax());
                after = t.kind() == K::Keyword && (to || t.text().eq_ignore_ascii_case("ASSIGNING"));
            }
            rowan::NodeOrToken::Node(n) => {
                if after {
                    out.push(n);
                }
                after = false;
            }
            _ => {}
        }
    }
    out
}

fn is_component(tokens: &[SyntaxToken], i: usize) -> bool {
    i > 0 && matches!(tokens[i - 1].kind(), K::Dash | K::Selector)
}

fn mentions(stmt: &Statement, name: &str) -> bool {
    stmt.tokens().iter().any(|t| t.text().eq_ignore_ascii_case(name))
}

/// The closing `ENDLOOP` of the loop at `index`, within the procedure.
fn closing(statements: &[Statement], index: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, stmt) in statements.iter().enumerate().skip(index + 1) {
        if is_boundary(stmt) {
            return None;
        }
        if stmt.kind() == K::LoopStmt || stmt.kind() == K::LoopAtScreenStmt {
            depth += 1;
        } else if stmt.kind() == K::EndLoopStmt {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

fn first_name(target: &SyntaxNode) -> String {
    if target.kind() == K::InlineDecl {
        return target_name(target).unwrap_or_default();
    }
    target.first_token().map(|t| t.text().to_uppercase()).unwrap_or_default()
}

struct Frame {
    guard: bool,
    uses: bool,
    leaves: bool,
}

fn binds_or_tests(stmt: &Statement, name: &str) -> bool {
    if stmt.kind() == K::UnassignStmt && mentions(stmt, name) {
        return true;
    }
    if fs_targets(stmt).iter().any(|t| target_name(t).as_deref() == Some(name)) {
        return true;
    }
    let tokens: Vec<String> = stmt.tokens().iter().map(|t| t.text().to_uppercase()).collect();
    (0..tokens.len().saturating_sub(2)).any(|i| {
        tokens[i] == name
            && tokens[i + 1] == "IS"
            && (tokens[i + 2] == "ASSIGNED"
                || (tokens[i + 2] == "NOT" && tokens.get(i + 3).is_some_and(|t| t == "ASSIGNED")))
    })
}

fn is_guard(stmt: &Statement, guards: &HashSet<String>) -> bool {
    let tokens = stmt.tokens();
    (0..tokens.len()).any(|i| {
        if is_component(&tokens, i) {
            return false;
        }
        let s = tokens[i].text().to_uppercase();
        (s == "SY"
            && tokens.get(i + 1).is_some_and(|t| t.text() == "-")
            && tokens.get(i + 2).is_some_and(|t| t.text().eq_ignore_ascii_case("SUBRC")))
            || guards.contains(&s)
    })
}

fn leaves(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::ReturnStmt
        | K::ExitStmt
        | K::ContinueStmt
        | K::CheckStmt
        | K::RaiseStmt
        | K::RaiseExceptionStmt
        | K::LeaveStmt
        | K::MessageStmt
        | K::AssertStmt => true,
        K::CallStmt | K::CallMethodStmt => stmt.tokens().iter().any(|t| t.text().to_lowercase().contains("raise")),
        _ => false,
    }
}

fn opens_block(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::IfStmt
        | K::CaseStmt
        | K::CaseTypeStmt
        | K::LoopStmt
        | K::LoopAtScreenStmt
        | K::DoStmt
        | K::WhileStmt
        | K::TryStmt
        | K::AtStmt
        | K::OnChangeStmt
        | K::ProvideStmt
        | K::CatchSystemExceptionsStmt => true,
        K::SelectStmt => stmt.block().is_some_and(|b| b.kind() == K::SelectBlock),
        _ => false,
    }
}

fn is_branch(stmt: &Statement) -> bool {
    matches!(
        stmt.kind(),
        K::ElseIfStmt | K::ElseStmt | K::WhenStmt | K::WhenOthersStmt | K::WhenTypeStmt | K::CatchStmt | K::CleanupStmt
    )
}

fn closes_block(stmt: &Statement) -> bool {
    matches!(
        stmt.kind(),
        K::EndIfStmt
            | K::EndCaseStmt
            | K::EndLoopStmt
            | K::EndDoStmt
            | K::EndWhileStmt
            | K::EndTryStmt
            | K::EndSelectStmt
            | K::EndAtStmt
            | K::EndOnStmt
            | K::EndProvideStmt
            | K::EndCatchStmt
    )
}

/// The first use of the field symbol from `from` on without a check before.
fn find_unchecked_use(
    statements: &[Statement],
    from: usize,
    name: &str,
    guards: &mut HashSet<String>,
    check_first: bool,
) -> Option<usize> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut checked = false;
    let mut saw_check = false;
    for (i, stmt) in statements.iter().enumerate().skip(from) {
        if is_boundary(stmt) {
            return None;
        }
        let kind = stmt.kind();
        if matches!(kind, K::MacroCallStmt | K::UnknownStmt) || binds_or_tests(stmt, name) {
            return None;
        }
        let is_condition = matches!(
            kind,
            K::IfStmt | K::ElseIfStmt | K::CaseStmt | K::WhenStmt | K::WhileStmt | K::CheckStmt | K::AssertStmt
        );
        let guard = is_condition && is_guard(stmt, guards);
        saw_check = saw_check || guard;
        if matches!(kind, K::CheckStmt | K::AssertStmt) && guard {
            checked = true;
        }
        if kind != K::FieldSymbolStmt && mentions(stmt, name) {
            if guard || checked || frames.iter().any(|f| f.guard) {
                frames.iter_mut().for_each(|f| f.uses = true);
            } else if !check_first || saw_check {
                return Some(i);
            }
        }
        if guard || frames.iter().any(|f| f.guard) {
            for target in write_targets(stmt) {
                guards.insert(first_name(&target));
            }
            guards.remove(name);
        }
        if leaves(stmt) {
            frames.iter_mut().for_each(|f| f.leaves = true);
        }
        if opens_block(stmt) {
            frames.push(Frame {
                guard,
                uses: false,
                leaves: false,
            });
        } else if is_branch(stmt) {
            let last = frames.last_mut()?;
            last.guard = last.guard || guard;
        } else if closes_block(stmt)
            && let Some(frame) = frames.pop()
            && frame.guard
            && (frame.leaves || !frame.uses)
        {
            checked = true;
        }
    }
    None
}

impl LoopTargetMisuse {
    fn nested_loop(&self, statements: &[Statement], out: &mut Vec<(Span, String)>) {
        let mut open: Vec<(usize, Option<String>)> = Vec::new();
        for (i, stmt) in statements.iter().enumerate() {
            if is_boundary(stmt) {
                open.clear();
            } else if stmt.kind() == K::EndLoopStmt {
                open.pop();
            } else if is_loop(stmt) {
                let target = direct_target(stmt);
                let name = target.as_ref().and_then(|(_, n)| target_name(n));
                let key = target.as_ref().zip(name.as_ref()).map(|((kind, _), name)| {
                    format!("{}{name}", if *kind == Target::Into { "INTO " } else { "ASSIGNING " })
                });
                let outer = key
                    .as_ref()
                    .and_then(|k| open.iter().rev().find(|(_, o)| o.as_ref() == Some(k)));
                if let (Some((_, node)), Some(name), Some((outer, _))) = (&target, &name, outer)
                    && let (Some(inner_end), Some(outer_end)) = (closing(statements, i), closing(statements, *outer))
                    && used_between(statements, inner_end + 1, outer_end, name)
                {
                    out.push((
                        statement_span(stmt),
                        format!(
                            "Inner LOOP reuses {}, the target of the enclosing LOOP, which is used after the inner ENDLOOP and then holds a row of the inner table",
                            crate::util::concat_node(node)
                        ),
                    ));
                }
                let parts = significant(stmt.syntax());
                let grouped = parts.windows(2).any(|w| is_word(&w[0], "GROUP") && is_word(&w[1], "BY"));
                open.push((i, if grouped { None } else { key }));
            } else if is_other_loop(stmt) {
                open.push((i, None));
            }
        }
    }

    fn reassigned_in_loop(&self, statements: &[Statement], out: &mut Vec<(Span, String)>) {
        let mut open: Vec<Option<String>> = Vec::new();
        for stmt in statements {
            if is_boundary(stmt) {
                open.clear();
            } else if stmt.kind() == K::EndLoopStmt {
                open.pop();
            } else if is_loop(stmt) {
                let assigning = direct_target(stmt)
                    .filter(|(k, _)| *k == Target::Assigning)
                    .and_then(|(_, n)| target_name(&n));
                open.push(assigning);
            } else if is_other_loop(stmt) {
                open.push(None);
            } else if open.iter().any(Option::is_some) {
                let node = match stmt.kind() {
                    K::UnassignStmt => stmt.syntax().children().find(|n| n.kind() == K::PathExpr),
                    K::AssignStmt | K::InsertInternalStmt | K::AppendStmt | K::CollectStmt | K::ModifyInternalStmt => {
                        direct_fs_target(stmt)
                    }
                    K::ReadTableStmt => direct_target(stmt)
                        .filter(|(k, _)| *k == Target::Assigning)
                        .map(|(_, n)| n),
                    _ => None,
                };
                let Some(node) = node else { continue };
                let Some(name) = target_name(&node) else { continue };
                if open.iter().any(|o| o.as_deref() == Some(name.as_str())) {
                    let what = match stmt.kind() {
                        K::AssignStmt => "ASSIGN",
                        K::UnassignStmt => "UNASSIGN",
                        _ => "ASSIGNING",
                    };
                    out.push((
                        statement_span(stmt),
                        format!(
                            "{what} {} inside the LOOP that assigns it, the field symbol of a running loop must not be bound to anything else",
                            crate::util::concat_node(&node)
                        ),
                    ));
                }
            }
        }
    }

    fn check_into_field_symbol(&self, statements: &[Statement], out: &mut Vec<(Span, String)>) {
        for (i, stmt) in statements.iter().enumerate() {
            if !is_loop(stmt) && stmt.kind() != K::ReadTableStmt {
                continue;
            }
            let Some((Target::Into, node)) = direct_target(stmt) else { continue };
            // REFERENCE INTO is no field symbol target
            let tokens = all_tokens(&node);
            let [fs] = tokens.as_slice() else { continue };
            if !fs.text().starts_with('<') || node.kind() != K::PathExpr {
                continue;
            }
            let name = fs.text().to_uppercase();
            if !only_bound_to_rows(statements, i, &name) {
                continue;
            }
            let what = if is_loop(stmt) { "LOOP AT" } else { "READ TABLE" };
            out.push((
                statement_span(stmt),
                format!("{what} ... INTO {} overwrites the row the field symbol points to, use ASSIGNING", fs.text()),
            ));
        }
    }

    fn used_after_loop(&self, statements: &[Statement], out: &mut Vec<(Span, String)>) {
        let mut open: Vec<Option<String>> = Vec::new();
        for (i, stmt) in statements.iter().enumerate() {
            if is_boundary(stmt) {
                open.clear();
                continue;
            }
            if stmt.kind() == K::EndLoopStmt {
                open.pop();
                continue;
            }
            let mut found = None;
            if is_loop(stmt) {
                let name = direct_target(stmt)
                    .filter(|(k, _)| *k == Target::Assigning)
                    .and_then(|(_, n)| target_name(&n));
                if let Some(name) = &name
                    && let Some(end) = closing(statements, i)
                    && !open.iter().any(|o| o.as_ref() == Some(name))
                {
                    let mut guards = loop_guards(statements, i, end, name);
                    if let Some(use_at) = find_unchecked_use(statements, end + 1, name, &mut guards, false) {
                        found = Some((
                            use_at,
                            name.clone(),
                            "after ENDLOOP, it points to the last row, or is not assigned when the loop processed no row",
                        ));
                    }
                }
                open.push(name);
            } else if is_other_loop(stmt) {
                open.push(None);
            } else if stmt.kind() == K::ReadTableStmt {
                let name = direct_target(stmt)
                    .filter(|(k, _)| *k == Target::Assigning)
                    .and_then(|(_, n)| target_name(&n));
                if let Some(name) = name
                    && let Some(use_at) = find_unchecked_use(statements, i + 1, &name, &mut HashSet::new(), true)
                {
                    found = Some((
                        use_at,
                        name,
                        "outside the check of sy-subrc, when the READ TABLE fails it is not assigned or points to an earlier row",
                    ));
                }
            }
            if let Some((use_at, name, what)) = found {
                let used = &statements[use_at];
                let token = used.tokens().into_iter().find(|t| t.text().eq_ignore_ascii_case(&name));
                let text = token.map(|t| t.text().to_string()).unwrap_or_default();
                let span = statement_span(used);
                if !out.iter().any(|(s, _)| s.start == span.start) {
                    out.push((span, format!("{text} is used {what}")));
                }
            }
        }
    }
}

fn direct_fs_target(stmt: &Statement) -> Option<SyntaxNode> {
    let parts = significant(stmt.syntax());
    for (i, e) in parts.iter().enumerate() {
        let to = stmt.kind() == K::AssignStmt && is_word(e, "TO");
        if (to || is_word(e, "ASSIGNING"))
            && let Some(n) = parts.get(i + 1).and_then(|n| n.as_node())
        {
            return Some(n.clone());
        }
    }
    None
}

fn used_between(statements: &[Statement], from: usize, to: usize, name: &str) -> bool {
    for stmt in statements.iter().take(to).skip(from) {
        if matches!(stmt.kind(), K::DataStmt | K::FieldSymbolStmt) {
            continue;
        }
        let mut whole: HashSet<SyntaxToken> = HashSet::new();
        for t in write_targets(stmt).into_iter().chain(fs_targets(stmt)) {
            if target_name(&t).as_deref() == Some(name) {
                whole.extend(all_tokens(&t));
            }
        }
        let tokens = stmt.tokens();
        for j in 0..tokens.len() {
            if tokens[j].text().eq_ignore_ascii_case(name) && !whole.contains(&tokens[j]) && !is_component(&tokens, j) {
                return stmt.kind() != K::UnassignStmt;
            }
        }
        if !whole.is_empty() {
            return false;
        }
    }
    false
}

fn loop_guards(statements: &[Statement], start: usize, end: usize, name: &str) -> HashSet<String> {
    let mut guards = HashSet::new();
    let parts = significant(statements[start].syntax());
    if let Some(source) = parts
        .iter()
        .position(|e| is_word(e, "AT"))
        .and_then(|i| parts.get(i + 1))
        .and_then(|e| e.as_node())
        .and_then(|n| n.first_token())
    {
        guards.insert(source.text().to_uppercase());
    }
    for stmt in &statements[start + 1..end] {
        for target in write_targets(stmt) {
            guards.insert(first_name(&target));
        }
    }
    guards.remove(name);
    guards
}

/// Whether the field symbol is declared in the procedure and every binding
/// there is an `ASSIGNING`.
fn only_bound_to_rows(statements: &[Statement], index: usize, name: &str) -> bool {
    let mut start = None;
    for i in (0..index).rev() {
        if is_starter(&statements[i]) {
            start = Some(i);
            break;
        }
        if is_boundary(&statements[i]) {
            return false;
        }
    }
    let Some(start) = start else { return false };
    let mut declared = false;
    let mut assigning = false;
    for stmt in &statements[start + 1..] {
        if is_boundary(stmt) {
            break;
        }
        if stmt.kind() == K::FieldSymbolStmt {
            let tokens = stmt.tokens();
            if tokens
                .iter()
                .find(|t| t.text().starts_with('<'))
                .is_some_and(|t| t.text().eq_ignore_ascii_case(name))
            {
                if tokens.iter().any(|t| t.text().eq_ignore_ascii_case("DEFAULT")) {
                    return false;
                }
                declared = true;
            }
            continue;
        }
        for target in fs_targets(stmt) {
            let fs = all_tokens(&target).into_iter().find(|t| t.text().starts_with('<'));
            if !fs.is_some_and(|t| t.text().eq_ignore_ascii_case(name)) {
                continue;
            }
            if stmt.kind() == K::AssignStmt {
                return false;
            }
            assigning = true;
            if target.kind() == K::InlineDecl {
                declared = true;
            }
        }
    }
    declared && assigning
}

impl Rule for LoopTargetMisuse {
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
        let statements: Vec<Statement> = file.statements().collect();
        let mut out = Vec::new();
        if self.nested_loop {
            self.nested_loop(&statements, &mut out);
        }
        if self.into_field_symbol {
            self.check_into_field_symbol(&statements, &mut out);
        }
        if self.reassigned_in_loop {
            self.reassigned_in_loop(&statements, &mut out);
        }
        if self.used_after_loop {
            self.used_after_loop(&statements, &mut out);
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(LoopTargetMisuse);
