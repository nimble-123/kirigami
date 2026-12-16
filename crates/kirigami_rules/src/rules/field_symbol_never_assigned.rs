//! `field_symbol_never_assigned`: local field symbols that are used but
//! never assigned in their procedure.

use crate::util::{StreamItem, has_direct_keyword, statement_stream, token_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

static META: Meta = Meta {
    id: "field_symbol_never_assigned",
    title: "Field symbol never assigned",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports a field symbol declared with `FIELD-SYMBOLS` in a method, form or \
                  function module that is used there but never assigned: no `ASSIGN … TO`, \
                  `ASSIGNING` or `FOR … IN` binds it, so using it ends in `GETWA_NOT_ASSIGNED`. \
                  The order of the statements is not checked. Uses in `IS ASSIGNED` and \
                  `UNASSIGN`, field symbols with `DEFAULT`, inline declarations and procedures \
                  with a macro call, an `INCLUDE` or a statement that cannot be parsed are not \
                  reported.",
    bad_example: "FIELD-SYMBOLS <type> TYPE ty_type.\nFIELD-SYMBOLS <attr> TYPE ty_attr.\nLOOP AT types ASSIGNING <type>.\n  CLEAR <attr>-author.\nENDLOOP.",
    good_example: "FIELD-SYMBOLS <type> TYPE ty_type.\nLOOP AT types ASSIGNING <type>.\n  CLEAR <type>-author.\nENDLOOP.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FieldSymbolNeverAssigned {}

fn is_field_symbol(t: &SyntaxToken) -> bool {
    t.kind() == K::Ident && t.text().starts_with('<') && t.text().ends_with('>')
}

fn prev_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.siblings_with_tokens(rowan::Direction::Prev)
        .skip(1)
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
}

/// The field symbol a path binds: a path of a single field symbol after
/// `ASSIGNING`, `TO` of `ASSIGN` or `FOR`/`GROUPS`/`OF` of a `FOR`.
fn binds(path: &SyntaxNode, stmt: K) -> Option<SyntaxToken> {
    let tokens: Vec<_> = path
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    if path.children().next().is_some() || tokens.len() != 1 || !is_field_symbol(&tokens[0]) {
        return None;
    }
    let before = prev_token(path)?.text().to_ascii_uppercase();
    let parent = path.parent()?.kind();
    let ok = match before.as_str() {
        "ASSIGNING" => true,
        "TO" => matches!(stmt, K::AssignStmt) && parent.is_statement(),
        "FOR" | "GROUPS" | "OF" => parent == K::ConstructorExpr,
        _ => false,
    };
    ok.then(|| tokens[0].clone())
}

#[derive(Default)]
struct Procedure {
    declared: BTreeMap<String, String>,
    assigned: HashSet<String>,
    used: HashMap<String, SyntaxToken>,
    skip: bool,
}

impl Procedure {
    fn walk(&mut self, stmt: &SyntaxNode) {
        let kind = stmt.kind();
        let mut skip_tokens: HashSet<SyntaxToken> = HashSet::new();
        for node in stmt.descendants() {
            match node.kind() {
                K::InlineDecl => {
                    for t in node.children_with_tokens().filter_map(|e| e.into_token()).filter(is_field_symbol) {
                        self.assigned.insert(t.text().to_ascii_uppercase());
                        skip_tokens.insert(t);
                    }
                }
                K::PathExpr => {
                    if let Some(t) = binds(&node, kind) {
                        self.assigned.insert(t.text().to_ascii_uppercase());
                        skip_tokens.insert(t);
                    }
                }
                K::ComparisonExpr
                    if node
                        .children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .any(|t| t.text().eq_ignore_ascii_case("ASSIGNED")) =>
                {
                    for t in node.descendants_with_tokens().filter_map(|e| e.into_token()) {
                        skip_tokens.insert(t);
                    }
                }
                _ => {}
            }
        }
        for t in stmt.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if is_field_symbol(&t) && !skip_tokens.contains(&t) {
                self.used.entry(t.text().to_ascii_uppercase()).or_insert(t);
            }
        }
    }
}

impl Rule for FieldSymbolNeverAssigned {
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
        let mut found = Vec::new();
        let mut current: Option<(&'static str, Procedure)> = None;
        for item in statement_stream(file.syntax()) {
            let StreamItem::Statement(node) = item else { continue };
            let Some(stmt) = Statement::cast(node.clone()) else { continue };
            match stmt.kind() {
                K::MethodStmt => current = Some(("method", Procedure::default())),
                K::FormStmt => current = Some(("form", Procedure::default())),
                K::FunctionStmt => current = Some(("function module", Procedure::default())),
                K::EndMethodStmt | K::EndFormStmt | K::EndFunctionStmt => {
                    if let Some((what, p)) = current.take()
                        && !p.skip
                    {
                        for (upper, name) in &p.declared {
                            if p.assigned.contains(upper) {
                                continue;
                            }
                            if let Some(token) = p.used.get(upper) {
                                found.push((
                                    token_span(token),
                                    format!("Field symbol {name} is never assigned in this {what}"),
                                ));
                            }
                        }
                    }
                }
                kind => {
                    let Some((_, p)) = current.as_mut() else { continue };
                    match kind {
                        K::UnknownStmt | K::MacroCallStmt | K::IncludeStmt => p.skip = true,
                        K::FieldSymbolStmt => {
                            if !(has_direct_keyword(&stmt, "STRUCTURE") && has_direct_keyword(&stmt, "DEFAULT"))
                                && let Some(t) = node
                                    .children_with_tokens()
                                    .filter_map(|e| e.into_token())
                                    .find(is_field_symbol)
                            {
                                p.declared.insert(t.text().to_ascii_uppercase(), t.text().to_string());
                            }
                        }
                        K::UnassignStmt => {}
                        _ => p.walk(&node),
                    }
                }
            }
        }
        found.sort_by_key(|(s, _)| s.start);
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(FieldSymbolNeverAssigned);
