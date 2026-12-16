//! `sql_value_conversion`: comparisons in SQL conditions whose value is
//! converted to the type of the database field.

use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "sql_value_conversion",
    title: "Implicit SQL Value Conversion",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Comparisons in SQL conditions where the value has to be converted to the type of \
                  the database field: integer to CHAR or NUMC, NUMC or CHAR to integer, and CHAR or \
                  NUMC values longer than the field.",
    bad_example: "SELECT * FROM zcounter INTO TABLE @DATA(lt_rows) WHERE numc_field > 0.",
    good_example: "SELECT * FROM zcounter INTO TABLE @DATA(lt_rows) WHERE numc_field > '0000'.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SqlValueConversion {}

fn first_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| !t.kind().is_trivia())
}

/// The database tables of a statement: the names after `FROM`, `UPDATE`,
/// `DELETE FROM` and the like.
fn tables(statement: &SyntaxNode) -> Vec<String> {
    statement
        .descendants()
        .filter(|n| n.kind() == K::SqlSource)
        .filter_map(|s| s.children().find(|c| c.kind() == K::TypeName))
        .map(|t| t.text().to_string().trim().to_ascii_uppercase())
        .collect()
}

impl Rule for SqlValueConversion {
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
        if !root.descendants().any(|n| n.kind() == K::SqlSelect || n.kind() == K::SqlSource) {
            return;
        }
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, String)> = Vec::new();
            for compare in root.descendants().filter(|n| n.kind() == K::ComparisonExpr) {
                // in a SQL condition
                let Some(statement) = compare.ancestors().find(|a| a.kind().is_statement()) else { continue };
                let sql = compare
                    .ancestors()
                    .take_while(|a| a != &statement)
                    .any(|a| a.kind() == K::SqlSelect)
                    || matches!(
                        statement.kind(),
                        K::UpdateDatabaseStmt | K::DeleteDatabaseStmt | K::ModifyDatabaseStmt
                    );
                if !sql {
                    continue;
                }
                let nodes: Vec<_> = compare.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                let [NodeOrToken::Node(field), NodeOrToken::Token(op), value] = nodes.as_slice() else { continue };
                if !matches!(op.kind(), K::Operator | K::Keyword) || field.kind() != K::PathExpr {
                    continue;
                }
                let field_name = field.text().to_string().trim().to_ascii_uppercase();
                if field_name.contains(['~', '-', '>']) {
                    continue;
                }
                let (source_type, token) = match value {
                    NodeOrToken::Token(t) if t.kind() == K::Number => (Type::Integer { bytes: 4 }, t.clone()),
                    NodeOrToken::Node(n) if n.kind() == K::Literal => {
                        let Some(t) = first_token(n) else { continue };
                        (ft.type_of(n), t)
                    }
                    NodeOrToken::Node(n) if n.kind() == K::SqlHost => {
                        let Some(inner) = n.children().next() else { continue };
                        let Some(t) = first_token(&inner) else { continue };
                        (ft.type_of(&inner), t)
                    }
                    _ => continue,
                };
                let Some(table) = tables(&statement).into_iter().find_map(|t| match ft.typer.ddic.lookup_table_or_view(&t) {
                    s @ Type::Structure(_) => Some(s),
                    _ => None,
                }) else {
                    continue;
                };
                let Some(target) = table.component(&field_name) else { continue };
                let message = match (&source_type, target) {
                    (Type::Integer { .. }, Type::Char(_)) => "Integer to CHAR conversion",
                    (Type::Integer { .. }, Type::Numc(_)) => "Integer to NUMC conversion",
                    (Type::Numc(_), Type::Integer { .. }) => "NUMC to Integer conversion",
                    (Type::Char(_), Type::Integer { .. }) => "CHAR to Integer conversion",
                    (Type::Char(a), Type::Char(b)) if a > b => "Source field longer than database field, CHAR -> CHAR",
                    (Type::Numc(a), Type::Numc(b)) if a > b => "Source field longer than database field, NUMC -> NUMC",
                    _ => continue,
                };
                found.push((token_span(&token), format!("{field_name}: {message}")));
            }
            found
        });
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(SqlValueConversion);
