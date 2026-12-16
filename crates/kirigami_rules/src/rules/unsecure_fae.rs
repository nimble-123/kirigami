//! `unsecure_fae`: `FOR ALL ENTRIES` whose driver table may be empty.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::symbols::{DeclKind, Owner};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unsecure_fae",
    title: "Unsecure FAE",
    group: Group::Performance,
    tags: &[],
    severity: Severity::Warning,
    description: "`FOR ALL ENTRIES IN itab` with an empty `itab` selects all rows. The driver table \
                  counts as checked if the `SELECT` is in the `IF`/`ELSEIF` branch of \
                  `itab IS NOT INITIAL`, `NOT itab IS INITIAL` or `lines( itab ) > 0` (also joined \
                  by `AND`), or if `IF itab IS INITIAL. RETURN. ENDIF.` or \
                  `CHECK itab IS NOT INITIAL.` precedes it in the procedure, at the same or an \
                  outer block level and not in a loop, and the table is not changed in between \
                  (nor by calls, if it is not a local variable or parameter). Objects with syntax \
                  errors are not checked.",
    bad_example: "SELECT * FROM t001 INTO TABLE @DATA(lt_t001) FOR ALL ENTRIES IN @lt_bukrs WHERE bukrs = @lt_bukrs-table_line.",
    good_example: "IF lt_bukrs IS NOT INITIAL.\n  SELECT * FROM t001 INTO TABLE @DATA(lt_t001) FOR ALL ENTRIES IN @lt_bukrs WHERE bukrs = @lt_bukrs-table_line.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnsecureFae {}

fn normalize(node: &SyntaxNode) -> String {
    node.text()
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

fn parts(cond: &SyntaxNode) -> (Vec<SyntaxNode>, Vec<String>) {
    if cond.kind() != K::LogicalExpr {
        return (vec![cond.clone()], Vec::new());
    }
    let operators = cond
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    (cond.children().collect(), operators)
}

/// `cond` is true only if `name` is not initial.
fn implies_not_initial(cond: &SyntaxNode, name: &str) -> bool {
    let (parts, operators) = parts(cond);
    if operators.iter().any(|o| o == "OR" || o == "EQUIV") {
        return false;
    }
    let accepted = [
        format!("{name} IS NOT INITIAL"),
        format!("NOT {name} IS INITIAL"),
        format!("LINES( {name} ) > 0"),
        format!("LINES( {name} ) GT 0"),
        format!("LINES( {name} ) <> 0"),
        format!("LINES( {name} ) NE 0"),
        format!("LINES( {name} ) >= 1"),
        format!("LINES( {name} ) GE 1"),
    ];
    parts.iter().any(|p| match p.kind() {
        K::ComparisonExpr => accepted.contains(&normalize(p)),
        K::NotExpr => p.children().next().is_some_and(|c| c.kind() == K::ComparisonExpr) && accepted.contains(&normalize(p)),
        K::ParenExpr => p.children().next().is_some_and(|c| implies_not_initial(&c, name)),
        K::LogicalExpr => implies_not_initial(p, name),
        _ => false,
    })
}

/// `cond` is false only if `name` is not initial.
fn negation_implies_not_initial(cond: &SyntaxNode, name: &str) -> bool {
    let (parts, operators) = parts(cond);
    if operators.iter().any(|o| o == "AND" || o == "EQUIV") {
        return false;
    }
    let accepted = [
        format!("{name} IS INITIAL"),
        format!("NOT {name} IS NOT INITIAL"),
        format!("LINES( {name} ) = 0"),
        format!("LINES( {name} ) EQ 0"),
        format!("LINES( {name} ) < 1"),
        format!("LINES( {name} ) LT 1"),
    ];
    parts.iter().any(|p| {
        let compare = p.kind() == K::ComparisonExpr
            || (p.kind() == K::NotExpr && p.children().next().is_some_and(|c| c.kind() == K::ComparisonExpr));
        compare && accepted.contains(&normalize(p))
    })
}

fn is_loop(node: &SyntaxNode) -> bool {
    matches!(
        node.kind(),
        K::LoopBlock | K::DoBlock | K::WhileBlock | K::SelectBlock | K::WithBlock | K::ProvideBlock
    )
}

fn is_procedure(node: &SyntaxNode) -> bool {
    matches!(node.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock)
}

/// The condition of a statement: the node after its keyword.
fn condition(statement: &SyntaxNode) -> Option<SyntaxNode> {
    statement.children().next()
}

/// `IF itab IS INITIAL. RETURN. ENDIF.` or `CHECK itab IS NOT INITIAL.`
fn leaves_if_initial(node: &SyntaxNode, name: &str) -> bool {
    if node.kind() == K::CheckStmt {
        return condition(node).is_some_and(|c| implies_not_initial(&c, name));
    }
    if node.kind() != K::IfBlock || node.children().any(|c| matches!(c.kind(), K::ElseClause | K::ElseIfClause)) {
        return false;
    }
    let Some(body) = node.children().find(|c| c.kind() == K::Body) else { return false };
    let statements: Vec<_> = body.descendants().filter(|n| n.kind().is_statement()).collect();
    if statements.len() != 1 || statements[0].kind() != K::ReturnStmt {
        return false;
    }
    node.children()
        .find(|c| c.kind() == K::IfStmt)
        .and_then(|s| condition(&s))
        .is_some_and(|c| negation_implies_not_initial(&c, name))
}

fn compact(node: &SyntaxNode) -> String {
    node.text().to_string().split_whitespace().collect::<String>().to_ascii_uppercase()
}

/// The statement writes the driver table or one of its parts.
fn writes(statement: &SyntaxNode, name: &str) -> bool {
    let Some(stmt) = Statement::cast(statement.clone()) else { return false };
    let mut targets = crate::util::write_targets(&stmt);
    targets.extend(crate::flow::statement_targets(statement));
    // ASSIGNING <fs>, field symbols as targets
    targets.extend(
        statement
            .descendants()
            .filter(|n| n.kind() == K::PathExpr)
            .filter(|n| n.first_token().is_some_and(|t| t.text().starts_with('<'))),
    );
    targets.iter().any(|t| {
        let text = compact(t);
        text == name
            || (text.starts_with(name)
                && text[name.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_' && c != '/'))
    })
}

fn calls(statement: &SyntaxNode) -> bool {
    matches!(
        statement.kind(),
        K::CallStmt
            | K::CallMethodStmt
            | K::CallFunctionStmt
            | K::PerformStmt
            | K::SubmitStmt
            | K::RaiseEventStmt
            | K::CallTransactionStmt
    ) || statement
        .descendants()
        .any(|n| n.kind() == K::ArgList && n.parent().is_some_and(|p| p.kind() == K::PathExpr))
}

impl UnsecureFae {
    fn is_checked(&self, info: &kirigami_semantic::info::FileInfo, statement: &SyntaxNode, name: &str) -> bool {
        let valid = {
            let re_ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '/' | '<' | '>' | '~'));
            match name.split_once("->").or_else(|| name.split_once("=>")) {
                Some((a, b)) => re_ok(a) && re_ok(b) && !b.contains(['<', '>']),
                None => re_ok(name),
            }
        };
        if !valid {
            return false;
        }
        let ancestors: Vec<SyntaxNode> = statement.ancestors().skip(1).collect();
        let in_procedure = ancestors.iter().any(is_procedure);
        let Some(procedure) = ancestors.iter().find(|a| is_procedure(a)).or(ancestors.last()).cloned() else {
            return false;
        };
        let local = in_procedure && self.is_local(info, &procedure, name);
        // from the statement outwards
        let mut child = statement.clone();
        for node in ancestors.iter() {
            if is_procedure(node) {
                break;
            }
            // the path below `node`
            let inner: Vec<&SyntaxNode> = ancestors.iter().take_while(|a| *a != node).collect();
            if node.kind() == K::Body
                && let Some(parent) = node.parent()
                && matches!(parent.kind(), K::IfBlock | K::ElseIfClause)
            {
                let header = parent
                    .children()
                    .find(|c| matches!(c.kind(), K::IfStmt | K::ElseIfStmt));
                if let Some(header) = header
                    && let Some(cond) = condition(&header)
                    && implies_not_initial(&cond, name)
                    && self.unchanged(&procedure, &inner, statement, u32::from(header.text_range().end()), name, local)
                {
                    return true;
                }
            }
            if node.kind() == K::Body && in_procedure && !node.ancestors().any(|a| is_loop(&a)) {
                for sibling in node.children() {
                    if sibling == child {
                        break;
                    }
                    if leaves_if_initial(&sibling, name)
                        && self.unchanged(&procedure, &inner, statement, u32::from(sibling.text_range().end()), name, local)
                    {
                        return true;
                    }
                }
            }
            child = node.clone();
        }
        false
    }

    fn is_local(&self, info: &kirigami_semantic::info::FileInfo, procedure: &SyntaxNode, name: &str) -> bool {
        if name.contains("->") || name.contains("=>") || name.starts_with('<') {
            return false;
        }
        let r = procedure.text_range();
        let inside = |s: u32| u32::from(r.start()) <= s && s < u32::from(r.end());
        let method = procedure
            .children()
            .find(|n| n.kind() == K::MethodStmt)
            .and_then(|m| m.children().find(|n| n.kind() == K::Name))
            .map(|n| n.text().to_string().trim().to_ascii_uppercase());
        info.symbols.decls.iter().any(|d| {
            d.name == name
                && d.kind != DeclKind::Type
                && ((d.owner == Owner::Local && inside(d.span.start))
                    || (d.kind == DeclKind::Parameter
                        && matches!(&d.owner, Owner::Member { method: Some(m), .. } if Some(m) == method.as_ref())))
        })
    }

    /// The driver table is not changed after the check and before the
    /// `SELECT`, nor in a loop around the `SELECT` inside the checked
    /// region.
    fn unchanged(
        &self,
        procedure: &SyntaxNode,
        inner: &[&SyntaxNode],
        statement: &SyntaxNode,
        from: u32,
        name: &str,
        local: bool,
    ) -> bool {
        let to = match inner.iter().rev().find(|n| is_loop(n)) {
            Some(l) => u32::from(l.text_range().end()),
            None => u32::from(statement.text_range().start()),
        };
        for s in procedure.descendants().filter(|n| n.kind().is_statement()) {
            let start = crate::util::node_span(&s).start;
            if &s == statement || start <= from || start >= to {
                continue;
            }
            if writes(&s, name) || (!local && calls(&s)) {
                return false;
            }
        }
        true
    }
}

impl Rule for UnsecureFae {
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
        let root = file.syntax();
        if !root.descendants().any(|n| n.kind() == K::SqlSelect) {
            return;
        }
        let info = cx.registry.info(cx.file.id);
        if info.syntax_errors {
            return;
        }
        let mut found: Vec<Span> = Vec::new();
        for select in root.descendants().filter(|n| n.kind() == K::SqlSelect) {
            let elements: Vec<_> = select.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
            let Some(i) = elements.windows(3).position(|w| {
                w.iter().map(|e| e.as_token().map(|t| t.text().to_ascii_uppercase()).unwrap_or_default()).collect::<Vec<_>>()
                    == ["FOR", "ALL", "ENTRIES"]
            }) else {
                continue;
            };
            let Some(for_token) = elements[i].as_token().cloned() else { continue };
            let source = elements[i + 3..]
                .iter()
                .skip_while(|e| e.as_token().is_some_and(|t| t.text() == "@" || t.text().eq_ignore_ascii_case("IN")))
                .find_map(|e| e.as_node().cloned());
            let Some(statement) = select.ancestors().find(|a| a.kind().is_statement()) else { continue };
            let checked = source.is_some_and(|s| self.is_checked(info, &statement, &compact(&s)));
            if !checked {
                found.push(token_span(&for_token));
            }
        }
        for span in found {
            cx.report(span, "Unsecure FAE".to_string());
        }
    }
}

declare_rule!(UnsecureFae);
