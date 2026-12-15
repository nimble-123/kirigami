//! `ambiguous_statement`: `DELETE` and `MODIFY` that read as internal and
//! as database table statement.

use crate::util::{join_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::Statement;
use kirigami_parser::abap::SyntaxKind as K;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "ambiguous_statement",
    title: "Check for ambigious statements",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `DELETE` and `MODIFY` that can mean an internal table and a database \
                  table, and bare `MODIFY dbtab.`, `INSERT dbtab.` and `UPDATE dbtab.`. Add \
                  `TABLE` or escape host variables with `@`.",
    bad_example: "DELETE foo FROM bar.\nMODIFY foo FROM bar.",
    good_example: "DELETE foo FROM @bar.\nDELETE TABLE itab FROM 2.\nMODIFY zfoo FROM @wa.\nMODIFY TABLE foo FROM bar.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AmbiguousStatement {}

impl Rule for AmbiguousStatement {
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
        let kind = stmt.kind();
        let mut dynamic = false;
        if !matches!(
            kind,
            K::DeleteDatabaseStmt
                | K::DeleteInternalStmt
                | K::ModifyInternalStmt
                | K::ModifyDatabaseStmt
                | K::InsertDatabaseStmt
                | K::UpdateDatabaseStmt
        ) {
            return;
        }
        let mut tokens = stmt.tokens();
        // a dynamic table name `(name)` counts as one word for MODIFY
        if matches!(kind, K::ModifyInternalStmt | K::ModifyDatabaseStmt)
            && tokens.get(1).is_some_and(|t| t.text() == "(")
            && tokens.get(3).is_some_and(|t| t.text() == ")")
        {
            tokens.drain(1..3);
            tokens[1] = tokens[0].clone();
            dynamic = true;
        }
        let words: Vec<&str> = tokens.iter().map(|t| t.text()).collect();
        if words.get(1).is_some_and(|w| w.eq_ignore_ascii_case("SCREEN")) {
            return;
        }
        let bare = words.len() == 2;
        let ambiguous = match kind {
            K::InsertDatabaseStmt | K::UpdateDatabaseStmt => bare,
            K::ModifyInternalStmt | K::ModifyDatabaseStmt
                if bare && ((dynamic || is_db_name(words[1])) || kind == K::ModifyInternalStmt) =>
            {
                true
            }
            K::DeleteDatabaseStmt | K::DeleteInternalStmt if bare => dynamic || is_db_name(words[1]),
            _ => {
                words.len() >= 4
                    && (dynamic || is_db_name(words[1]))
                    && words[2].eq_ignore_ascii_case("FROM")
                    && is_simple_source(&tokens[3..])
            }
        };
        if ambiguous {
            cx.report(statement_span(stmt), "Ambiguous statement. Use explicit syntax.");
        }
    }
}

/// A database table name as abaplint's `DatabaseTable` reads it:
/// `*`-prefix, namespace and word characters only.
fn is_db_name(word: &str) -> bool {
    let w = word.strip_prefix('*').unwrap_or(word);
    let w = match w.strip_prefix('/') {
        Some(rest) => match rest.find('/') {
            Some(i) if i > 0 && rest[..i].chars().all(is_word) => &rest[i + 1..],
            _ => return false,
        },
        None => w,
    };
    !w.is_empty() && w.chars().all(is_word)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A source that is no host variable (`@x`), no `TABLE x` and has no
/// further additions: one operand.
fn is_simple_source(tokens: &[kirigami_parser::abap::SyntaxToken]) -> bool {
    let text = join_tokens(tokens);
    !text.is_empty()
        && !text.starts_with('@')
        && !tokens[0].text().eq_ignore_ascii_case("TABLE")
        && !text.contains(' ')
}

declare_rule!(AmbiguousStatement);
