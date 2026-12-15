//! `no_mandt_in_database_operations`: the client in Open SQL.

use crate::util::token_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::Registry;
use kirigami_semantic::info::TableKey;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static META: Meta = Meta {
    id: "no_mandt_in_database_operations",
    title: "No MANDT in database operations",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Do not specify the client in database operations; the ABAP runtime handles \
                  it. Reports conditions on `MANDT` (by name, not by type) unless the table is \
                  client independent, and `CLIENT SPECIFIED` and `USING CLIENT`. Dynamic SQL is \
                  not checked.",
    bad_example: "SELECT * FROM zcustomers\n  CLIENT SPECIFIED\n  WHERE mandt = @sy-mandt\n  INTO TABLE @DATA(customers).",
    good_example: "SELECT * FROM zcustomers\n  INTO TABLE @DATA(customers).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoMandtInDatabaseOperations {}

impl Rule for NoMandtInDatabaseOperations {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            statements: true,
            ..Interests::NONE
        }
    }

    fn check_statement(&self, stmt: &Statement, cx: &mut Context<'_>) {
        if !matches!(
            stmt.kind(),
            K::DeleteDatabaseStmt
                | K::InsertDatabaseStmt
                | K::ModifyDatabaseStmt
                | K::OpenCursorStmt
                | K::SelectStmt
                | K::UpdateDatabaseStmt
                | K::WithStmt
        ) {
            return;
        }
        if let Some(token) = mandt_in_condition(stmt.syntax(), cx.registry) {
            cx.report(token_span(&token), META.title);
            return;
        }
        let tokens = stmt.tokens();
        let word = |i: usize| tokens.get(i).map(|t| t.text().to_ascii_uppercase());
        for i in 0..tokens.len() {
            let (current, next) = (word(i).unwrap_or_default(), word(i + 1).unwrap_or_default());
            let at = if current == "CLIENT" && next == "SPECIFIED" {
                i
            } else if current == "USING" && (next == "CLIENT" || next == "CLIENTS") {
                i + 1
            } else if current == "USING" && next == "ALL" && word(i + 2).as_deref() == Some("CLIENTS") {
                i + 2
            } else {
                continue;
            };
            cx.report(token_span(&tokens[at]), META.title);
            return;
        }
    }
}

/// The first field `MANDT` or `alias~MANDT` in an SQL condition whose table
/// may be client dependent.
fn mandt_in_condition(stmt: &SyntaxNode, registry: &Registry) -> Option<SyntaxToken> {
    let mut tables: Option<HashMap<String, String>> = None;
    for path in stmt.descendants().filter(|n| n.kind() == K::PathExpr) {
        let in_condition = path
            .ancestors()
            .skip(1)
            .take_while(|a| a != stmt)
            .try_fold(false, |cond, a| match a.kind() {
                K::SqlHost => None,
                K::ComparisonExpr => Some(true),
                _ => Some(cond),
            });
        if in_condition != Some(true) {
            continue;
        }
        let name: String = path
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia())
            .map(|t| t.text().to_ascii_uppercase())
            .collect();
        let alias = match name.strip_suffix("~MANDT") {
            Some(a) => Some(a.to_string()),
            None if name == "MANDT" => None,
            None => continue,
        };
        let tables = tables.get_or_insert_with(|| tables_of(stmt));
        let candidates: Vec<Option<&String>> = match &alias {
            None => tables.values().map(Some).collect(),
            Some(a) => vec![tables.get(a)],
        };
        let reported = candidates.is_empty()
            || candidates
                .iter()
                .any(|t| t.is_none_or(|t| !client_independent(t, registry)));
        if reported {
            return path
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| !t.kind().is_trivia());
        }
    }
    None
}

/// The tables of the statement by name and by alias.
fn tables_of(stmt: &SyntaxNode) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for source in stmt.descendants().filter(|n| matches!(n.kind(), K::SqlSource | K::SqlJoin)) {
        let mut table: Option<String> = None;
        let mut after_as = false;
        for e in source.children_with_tokens() {
            match e {
                rowan::NodeOrToken::Node(n) if n.kind() == K::TypeName => {
                    let name = n.text().to_string().to_ascii_uppercase();
                    out.insert(name.clone(), name.clone());
                    table = Some(name);
                    after_as = false;
                }
                rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    after_as = t.text().eq_ignore_ascii_case("AS");
                }
                rowan::NodeOrToken::Token(t) if t.kind() == K::Ident && after_as => {
                    if let Some(table) = table.take() {
                        out.insert(t.text().to_ascii_uppercase(), table);
                    }
                    after_as = false;
                }
                _ => {}
            }
        }
    }
    out
}

/// Whether the table is known to be client independent: a table of the
/// run whose metadata says so, or `T000`.
fn client_independent(name: &str, registry: &Registry) -> bool {
    let Some(object) = registry.find("TABL", name) else {
        return name == "T000";
    };
    let Some((_, info)) = registry.files_of(object).find(|(_, i)| i.metadata) else {
        return false;
    };
    if info.table_client_dependent {
        return false;
    }
    for key in &info.table_keys {
        match key {
            // a known include: abaplint compares its component names with
            // the fields of the table, which never matches
            TableKey::Include(s) => {
                if ["TABL", "VIEW", "DDLS"].iter().any(|t| registry.find(t, s).is_some()) {
                    return false;
                }
            }
            TableKey::Field(client) => return *client == Some(false),
        }
    }
    false
}

declare_rule!(NoMandtInDatabaseOperations);
