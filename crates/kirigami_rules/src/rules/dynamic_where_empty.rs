//! `dynamic_where_empty`: a dynamic `WHERE (lv)` whose variable can be
//! empty when the statement is reached.

use crate::util::{concat_node, has_syntax_errors, token_span, write_targets};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "dynamic_where_empty",
    title: "Dynamic WHERE can be empty",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports a dynamic `WHERE (lv)` of `SELECT`, `OPEN CURSOR`, `DELETE FROM`, \
                  `UPDATE` or `MODIFY FROM ( SELECT ... )` whose variable can reach the \
                  statement empty: then the statement works on every row. `lv` must be a local \
                  `DATA` of the procedure without a value, and no path before the statement \
                  definitely assigns it (assignments in `IF` without `ELSE`, in loops or `TRY` \
                  do not count). Not reported: other conditions besides `(lv)`, guards such as \
                  `IF lv IS INITIAL. RETURN.`, `CHECK lv IS NOT INITIAL` or the statement inside \
                  `IF lv IS NOT INITIAL`, `UP TO n ROWS` (option `skip_up_to`), `lv` passed to \
                  `PERFORM`, `CALL FUNCTION`, `ASSIGN` or a reference, procedures with macros.",
    bad_example: "METHOD read.\n  DATA lv_where TYPE string.\n  IF iv_matnr IS NOT INITIAL.\n    lv_where = |MATNR = @IV_MATNR|.\n  ENDIF.\n  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt_marc.\nENDMETHOD.",
    good_example: "METHOD read.\n  DATA lv_where TYPE string.\n  IF iv_matnr IS NOT INITIAL.\n    lv_where = |MATNR = @IV_MATNR|.\n  ENDIF.\n  IF lv_where IS INITIAL.\n    RETURN.\n  ENDIF.\n  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt_marc.\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "select", description: "Check `SELECT` and `SELECT` loops (default true)." },
        OptionDoc { name: "open_cursor", description: "Check `OPEN CURSOR` (default true)." },
        OptionDoc { name: "delete_database", description: "Check `DELETE FROM dbtab` (default true)." },
        OptionDoc { name: "update_database", description: "Check `UPDATE dbtab SET` (default true)." },
        OptionDoc { name: "modify_database", description: "Check `MODIFY dbtab FROM ( SELECT ... )` (default true)." },
        OptionDoc { name: "ignore_tables", description: "Database tables not checked, case-insensitive." },
        OptionDoc { name: "skip_up_to", description: "Skip statements with `UP TO n ROWS` (default true)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DynamicWhereEmpty {
    pub select: bool,
    pub open_cursor: bool,
    pub delete_database: bool,
    pub update_database: bool,
    pub modify_database: bool,
    pub ignore_tables: Vec<String>,
    pub skip_up_to: bool,
}

impl Default for DynamicWhereEmpty {
    fn default() -> Self {
        DynamicWhereEmpty {
            select: true,
            open_cursor: true,
            delete_database: true,
            update_database: true,
            modify_database: true,
            ignore_tables: Vec::new(),
            skip_up_to: true,
        }
    }
}

/// Statements after which the rest of the block does not run.
const LEAVING: &[K] = &[
    K::ReturnStmt,
    K::ExitStmt,
    K::ContinueStmt,
    K::RaiseStmt,
    K::RaiseExceptionStmt,
    K::LeaveStmt,
    K::StopStmt,
    K::RejectStmt,
];

/// Statements that can change the variable without a target.
const ESCAPING: &[K] = &[K::AssignStmt, K::GetReferenceStmt, K::PerformStmt, K::CallFunctionStmt];

struct DynamicWhere {
    token: SyntaxToken,
    name: String,
    table: Option<String>,
    up_to: bool,
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

fn is_word(e: &SyntaxElement, word: &str) -> bool {
    e.as_token()
        .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// The table of a `SqlSource`, `None` if dynamic.
fn table_of(source: &SyntaxNode) -> Option<String> {
    let name = source.children().find(|n| n.kind() == K::TypeName)?;
    Some(concat_node(&name).to_uppercase())
}

impl DynamicWhereEmpty {
    fn find(&self, stmt: &Statement) -> Option<DynamicWhere> {
        let node = stmt.syntax();
        let select = || node.children().find(|n| n.kind() == K::SqlSelect);
        let (top, mut table) = match stmt.kind() {
            K::SelectStmt if self.select => (select()?, None),
            K::OpenCursorStmt if self.open_cursor => (select()?, None),
            K::DeleteDatabaseStmt if self.delete_database => (node.clone(), None),
            K::UpdateDatabaseStmt if self.update_database => (node.clone(), None),
            K::ModifyDatabaseStmt if self.modify_database => {
                let table = node.children().find(|n| n.kind() == K::SqlSource).and_then(|s| table_of(&s));
                (select()?, table)
            }
            _ => return None,
        };
        let parts = significant(&top);
        if table.is_none() {
            let from = parts.iter().position(|e| is_word(e, "FROM"));
            let source = match from {
                Some(i) => parts[i + 1..].iter().find_map(|e| e.as_node().filter(|n| n.kind() == K::SqlSource).cloned()),
                None => top.children().find(|n| n.kind() == K::SqlSource),
            };
            table = source.and_then(|s| table_of(&s));
        }
        let where_at = parts.iter().position(|e| is_word(e, "WHERE"))?;
        let dynamic = parts.get(where_at + 1)?.as_node()?.clone();
        if dynamic.kind() != K::Dynamic {
            return None;
        }
        let inner = significant(&dynamic);
        let [l, name, r] = inner.as_slice() else { return None };
        let token = name.as_token()?.clone();
        if l.kind() != K::LParen || r.kind() != K::RParen || token.kind() != K::Ident {
            return None;
        }
        let up_to = parts
            .windows(2)
            .any(|w| is_word(&w[0], "UP") && is_word(&w[1], "TO"));
        Some(DynamicWhere {
            name: token.text().to_uppercase(),
            token,
            table,
            up_to,
        })
    }
}

/// The parts of a condition as abaplint's `Cond` has them: operands and the
/// operator keywords, nested `AND`/`OR` without parentheses flattened.
fn cond_parts(cond: &SyntaxNode) -> Vec<SyntaxElement> {
    if cond.kind() != K::LogicalExpr {
        return vec![SyntaxElement::Node(cond.clone())];
    }
    let mut out = Vec::new();
    for e in significant(cond) {
        match e.as_node() {
            Some(n) if n.kind() == K::LogicalExpr => out.extend(cond_parts(n)),
            _ => out.push(e),
        }
    }
    out
}

fn has_operator(parts: &[SyntaxElement], operators: &[&str]) -> bool {
    parts.iter().any(|e| operators.iter().any(|o| is_word(e, o)))
}

fn normalized(node: &SyntaxNode) -> String {
    concat_node(node).to_uppercase()
}

const POSITIVE: &[&str] = &[
    "{} IS NOT INITIAL",
    "NOT {} IS INITIAL",
    "LINES( {} ) > 0",
    "LINES( {} ) GT 0",
    "LINES( {} ) <> 0",
    "LINES( {} ) NE 0",
    "LINES( {} ) >= 1",
    "LINES( {} ) GE 1",
];

const NEGATIVE: &[&str] = &[
    "{} IS INITIAL",
    "NOT {} IS NOT INITIAL",
    "LINES( {} ) = 0",
    "LINES( {} ) EQ 0",
    "LINES( {} ) < 1",
    "LINES( {} ) LT 1",
];

fn matches_any(text: &str, patterns: &[&str], name: &str) -> bool {
    patterns.iter().any(|p| p.replace("{}", name) == text)
}

/// The condition is true only if the variable is not initial.
fn implies_not_initial(cond: &SyntaxNode, name: &str) -> bool {
    let parts = cond_parts(cond);
    if has_operator(&parts, &["OR", "EQUIV"]) {
        return false;
    }
    parts.iter().filter_map(|e| e.as_node()).any(|n| match n.kind() {
        K::ParenExpr => n
            .children()
            .next()
            .is_some_and(|inner| implies_not_initial(&inner, name)),
        _ => matches_any(&normalized(n), POSITIVE, name),
    })
}

/// The condition is false only if the variable is not initial.
fn negation_implies_not_initial(cond: &SyntaxNode, name: &str) -> bool {
    let parts = cond_parts(cond);
    if has_operator(&parts, &["AND", "EQUIV"]) {
        return false;
    }
    parts
        .iter()
        .filter_map(|e| e.as_node())
        .any(|n| n.kind() != K::ParenExpr && matches_any(&normalized(n), NEGATIVE, name))
}

fn condition(stmt: &SyntaxNode) -> Option<SyntaxNode> {
    stmt.children().next()
}

fn is_positive(stmt: Option<&SyntaxNode>, name: &str) -> bool {
    stmt.and_then(condition).is_some_and(|c| implies_not_initial(&c, name))
}

fn is_negative(stmt: Option<&SyntaxNode>, name: &str) -> bool {
    stmt.and_then(condition).is_some_and(|c| negation_implies_not_initial(&c, name))
}

fn first_of(node: &SyntaxNode, kind: K) -> Option<SyntaxNode> {
    node.children().find(|n| n.kind() == kind)
}

fn is_empty_literal(text: &str) -> bool {
    let t = text.trim();
    (t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') && t[1..t.len() - 1].trim().is_empty())
        || t == "``"
        || t == "||"
}

/// The items of a body: statements (chain parts one by one) and blocks.
fn items(body: &SyntaxNode) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    for child in body.children() {
        if child.kind() == K::ChainStmt {
            out.extend(child.children().filter(|n| n.kind().is_statement()));
        } else {
            out.push(child);
        }
    }
    out
}

/// Whether a token at `i` is a component name (after `-`, `->`, `=>`).
fn is_component(tokens: &[SyntaxToken], i: usize) -> bool {
    i > 0 && matches!(tokens[i - 1].kind(), K::Dash | K::Selector)
}

struct Analysis<'a> {
    name: &'a str,
}

impl Analysis<'_> {
    fn name_tokens(&self, stmt: &Statement) -> bool {
        let tokens = stmt.tokens();
        (0..tokens.len()).any(|i| tokens[i].text().eq_ignore_ascii_case(self.name) && !is_component(&tokens, i))
    }

    fn escapes(&self, stmt: &Statement) -> bool {
        if !self.name_tokens(stmt) {
            return false;
        }
        if ESCAPING.contains(&stmt.kind()) {
            return true;
        }
        let refs = stmt.syntax().descendants().any(|n| {
            n.kind() == K::ConstructorExpr
                && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("REF"))
                && n.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .any(|t| t.text().eq_ignore_ascii_case(self.name))
        });
        let tokens = stmt.tokens();
        refs || tokens.windows(2).any(|w| {
            w[0].text().eq_ignore_ascii_case("REFERENCE") && w[1].text().eq_ignore_ascii_case("INTO")
        }) || tokens
            .iter()
            .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("ASSIGNING"))
    }

    fn is_write(&self, stmt: &Statement) -> bool {
        let starts = |n: &SyntaxNode| {
            n.kind() == K::PathExpr
                && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case(self.name))
        };
        if write_targets(stmt).iter().any(starts) {
            return true;
        }
        // statements that change their first operand or the one after IN
        let parts = significant(stmt.syntax());
        match stmt.kind() {
            K::TranslateStmt | K::CondenseStmt | K::ShiftStmt | K::OverlayStmt => {
                parts.iter().filter_map(|e| e.as_node()).next().is_some_and(starts)
            }
            K::ReplaceStmt => parts
                .iter()
                .position(|e| is_word(e, "IN"))
                .and_then(|i| parts.get(i + 1))
                .and_then(|e| e.as_node())
                .is_some_and(starts),
            _ => false,
        }
    }

    /// `CLEAR lv`, `FREE lv`, `REFRESH lv`, `lv = ''` and the like.
    fn is_empty_write(&self, stmt: &Statement) -> bool {
        let node = stmt.syntax();
        let is_name = |n: &SyntaxNode| n.kind() == K::PathExpr && normalized(n) == self.name;
        match stmt.kind() {
            K::ClearStmt => {
                let targets: Vec<SyntaxNode> = node.children().filter(|n| n.kind() == K::PathExpr).collect();
                targets.len() == 1 && is_name(&targets[0]) && !significant(node).iter().any(|e| is_word(e, "WITH"))
            }
            K::FreeStmt | K::RefreshStmt => {
                let targets: Vec<SyntaxNode> = node.children().filter(|n| n.kind() == K::PathExpr).collect();
                targets.len() == 1 && is_name(&targets[0])
            }
            K::AssignmentStmt => {
                let parts: Vec<SyntaxElement> =
                    significant(node).into_iter().filter(|e| e.kind() != K::Period).collect();
                let [target, op, source] = parts.as_slice() else { return false };
                if !target.as_node().is_some_and(is_name) || op.as_token().is_none_or(|t| t.text() != "=") {
                    return false;
                }
                let text = match source {
                    SyntaxElement::Node(n) => normalized(n),
                    SyntaxElement::Token(t) => t.text().to_uppercase(),
                };
                is_empty_literal(&text) || text == "VALUE #( )"
            }
            _ => false,
        }
    }

    /// "The variable is definitely set, or the rest is not reached" after
    /// the item.
    fn apply(&self, assigned: bool, node: &SyntaxNode) -> bool {
        if let Some(stmt) = Statement::cast(node.clone()) {
            let kind = stmt.kind();
            if LEAVING.contains(&kind) {
                return true;
            }
            if matches!(kind, K::CheckStmt | K::AssertStmt) && is_positive(Some(node), self.name) {
                return true;
            }
            if self.is_empty_write(&stmt) {
                return false;
            }
            if self.is_write(&stmt) {
                return true;
            }
            return assigned;
        }
        match node.kind() {
            K::ChainStmt => items(node).iter().fold(assigned, |a, n| self.apply(a, n)),
            K::IfBlock => {
                let cond = first_of(node, K::IfStmt);
                let body = first_of(node, K::Body);
                if is_negative(cond.as_ref(), self.name)
                    && (self.eval_body(body.as_ref())
                        || body.as_ref().is_some_and(|b| {
                            b.descendants().any(|d| {
                                LEAVING.contains(&d.kind()) || matches!(d.kind(), K::MessageStmt | K::CheckStmt)
                            })
                        }))
                {
                    return true;
                }
                let Some(else_clause) = first_of(node, K::ElseClause) else { return assigned };
                let mut bodies = vec![body];
                bodies.extend(
                    node.children()
                        .filter(|n| n.kind() == K::ElseIfClause)
                        .map(|c| first_of(&c, K::Body)),
                );
                bodies.push(first_of(&else_clause, K::Body));
                if bodies.iter().all(|b| self.eval_body(b.as_ref())) {
                    true
                } else {
                    assigned
                }
            }
            K::CaseBlock => {
                let whens: Vec<SyntaxNode> = node.children().filter(|n| n.kind() == K::WhenClause).collect();
                if !whens.iter().any(|w| first_of(w, K::WhenOthersStmt).is_some()) {
                    return assigned;
                }
                if whens.iter().all(|w| self.eval_body(first_of(w, K::Body).as_ref())) {
                    true
                } else {
                    assigned
                }
            }
            _ => assigned,
        }
    }

    fn eval_body(&self, body: Option<&SyntaxNode>) -> bool {
        let Some(body) = body else { return false };
        items(body).iter().fold(false, |a, n| self.apply(a, n))
    }
}

/// `DATA lv` of the procedure, not a component of `BEGIN OF`.
fn declaration(procedure: &SyntaxNode, name: &str) -> Option<SyntaxNode> {
    let mut depth = 0usize;
    for stmt in procedure.descendants().filter(|n| n.kind() == K::DataStmt) {
        let Some(decl) = first_of(&stmt, K::Declaration) else { continue };
        let words: Vec<String> = significant(&decl)
            .iter()
            .take(2)
            .filter_map(|e| e.as_token().map(|t| t.text().to_uppercase()))
            .collect();
        if words.first().is_some_and(|w| w == "BEGIN") && words.get(1).is_some_and(|w| w == "OF") {
            depth += 1;
            continue;
        }
        if words.first().is_some_and(|w| w == "END") && words.get(1).is_some_and(|w| w == "OF") {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth > 0 {
            continue;
        }
        let ident = significant(&decl).into_iter().find_map(|e| e.into_token()).filter(|t| t.kind() == K::Ident);
        if ident.is_some_and(|t| t.text().eq_ignore_ascii_case(name)) {
            return Some(decl);
        }
    }
    None
}

fn is_empty_declaration(decl: &SyntaxNode) -> bool {
    let tokens: Vec<SyntaxToken> = decl
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    let Some(at) = tokens
        .iter()
        .position(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE"))
    else {
        return true;
    };
    let rest: Vec<String> = tokens[at + 1..].iter().map(|t| t.text().to_uppercase()).collect();
    let rest = rest.join(" ");
    rest == "IS INITIAL" || is_empty_literal(&rest)
}

/// Whether the variable can be empty when the statement is reached.
fn can_be_empty(procedure: &SyntaxNode, statements: &[Statement], stmt: &Statement, name: &str) -> bool {
    let Some(decl) = declaration(procedure, name) else { return false };
    if !is_empty_declaration(&decl) {
        return false;
    }
    let analysis = Analysis { name };
    if statements.iter().any(|s| s != stmt && analysis.escapes(s)) {
        return false;
    }
    // the containers from the procedure down to the statement
    let mut path: Vec<(SyntaxNode, SyntaxNode)> = Vec::new();
    let mut child = stmt.syntax().clone();
    while let Some(parent) = child.parent() {
        path.push((parent.clone(), child.clone()));
        if &parent == procedure {
            break;
        }
        child = parent;
    }
    path.reverse();
    let mut assigned = false;
    for (container, child) in &path {
        match container.kind() {
            K::Body | K::ChainStmt => {
                for sibling in items(container) {
                    if &sibling == child || sibling.text_range().contains_range(child.text_range()) {
                        break;
                    }
                    assigned = analysis.apply(assigned, &sibling);
                }
            }
            K::IfBlock => {
                let cond = first_of(container, K::IfStmt);
                if child.kind() == K::Body && is_positive(cond.as_ref(), name) {
                    return false;
                }
                if child.kind() == K::ElseClause && is_negative(cond.as_ref(), name) {
                    return false;
                }
            }
            K::ElseIfClause => {
                if child.kind() == K::Body && is_positive(first_of(container, K::ElseIfStmt).as_ref(), name) {
                    return false;
                }
            }
            K::WhileBlock => {
                if child.kind() == K::Body && is_positive(first_of(container, K::WhileStmt).as_ref(), name) {
                    return false;
                }
            }
            _ => {}
        }
    }
    !assigned
}

impl Rule for DynamicWhereEmpty {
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
        let procedures: Vec<SyntaxNode> = file
            .syntax()
            .descendants()
            .filter(|n| matches!(n.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock))
            .collect();
        let mut out = Vec::new();
        for procedure in procedures {
            let statements: Vec<Statement> = procedure.descendants().filter_map(Statement::cast).collect();
            if statements
                .iter()
                .any(|s| matches!(s.kind(), K::MacroCallStmt | K::UnknownStmt))
                || procedure.descendants().any(|n| n.kind() == K::DefineBlock)
            {
                continue;
            }
            for stmt in &statements {
                let Some(found) = self.find(stmt) else { continue };
                if found.up_to && self.skip_up_to {
                    continue;
                }
                if found
                    .table
                    .as_ref()
                    .is_some_and(|t| self.ignore_tables.iter().any(|i| i.eq_ignore_ascii_case(t)))
                {
                    continue;
                }
                if !can_be_empty(&procedure, &statements, stmt, &found.name) {
                    continue;
                }
                out.push((
                    token_span(&found.token),
                    format!(
                        "Dynamic WHERE ({}) can be empty here, the statement then works on every row",
                        found.token.text()
                    ),
                ));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(DynamicWhereEmpty);
