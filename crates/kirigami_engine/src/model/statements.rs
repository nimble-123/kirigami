//! The statement stream (`kirigami model --statements`, FR-36): every
//! statement of a file with a kind name that stays stable across patch
//! releases.
//!
//! The kind of a statement is the kind of its syntax node without the
//! suffix `Stmt` (`CallFunctionStmt` is `CallFunction`), with these
//! exceptions:
//!
//! | Node | Kind |
//! |---|---|
//! | `UnknownStmt` | `Unknown` |
//! | `MethodStmt` | `MethodImplementation` |
//! | `SelectStmt` that opens a `SelectBlock` (a `SELECT` loop) | `SelectLoop` |
//!
//! Empty statements (a lone period) are not listed and not counted.

use super::Lines;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

/// The statements of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileStatements {
    pub file: String,
    pub statements: Vec<StatementFact>,
}

/// A line and a column, both 1-based; columns count UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pos {
    pub line: u32,
    pub column: u32,
}

/// One statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementFact {
    pub kind: String,
    pub start: Pos,
    pub end: Pos,
    /// The statement's text with its whitespace and comments collapsed to
    /// single blanks, the chain head of a chained statement included.
    pub text: String,
    /// The kind of the opening statement of the innermost block that holds
    /// the statement (`MethodImplementation` inside a method).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_parent: Option<String>,
    /// For a macro call: the kinds of the statements its expansion has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expansion: Option<Vec<String>>,
}

/// The stable name of a statement kind (see the module documentation).
pub fn kind_name(node: &SyntaxNode) -> String {
    match node.kind() {
        K::UnknownStmt => "Unknown".into(),
        K::MethodStmt => "MethodImplementation".into(),
        K::SelectStmt if node.parent().is_some_and(|p| p.kind() == K::SelectBlock) => {
            "SelectLoop".into()
        }
        k => {
            let name = format!("{k:?}");
            name.strip_suffix("Stmt").unwrap_or(&name).to_string()
        }
    }
}

/// All stable kind names, sorted: the documented list.
pub fn kind_names() -> Vec<String> {
    let mut out: Vec<String> = K::ALL
        .iter()
        .filter(|k| k.is_statement() && **k != K::EmptyStmt)
        .map(|k| match k {
            K::UnknownStmt => "Unknown".to_string(),
            K::MethodStmt => "MethodImplementation".to_string(),
            k => {
                let name = format!("{k:?}");
                name.strip_suffix("Stmt").unwrap_or(&name).to_string()
            }
        })
        .chain(std::iter::once("SelectLoop".to_string()))
        .collect();
    out.sort();
    out
}

/// The statements a statement count covers: every statement node but the
/// empty statement, the parts of a chained statement one by one.
pub fn counted(root: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> + use<> {
    kirigami_parser::abap::ast::structure(root)
        .filter(|n| n.kind().is_statement() && n.kind() != K::EmptyStmt)
}

/// The text of a statement as written out (a chain part with the chain
/// head before it), comments left out and whitespace collapsed to single
/// blanks.
pub fn statement_text(node: &SyntaxNode) -> String {
    use kirigami_parser::abap::ast::{AstNode, Statement};
    let head = Statement::cast(node.clone()).and_then(|s| s.head());
    let mut out = String::new();
    let mut space = false;
    let mut push = |n: &SyntaxNode, out: &mut String| {
        for t in n.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if t.kind().is_trivia() {
                space = !out.is_empty();
            } else {
                if space {
                    out.push(' ');
                    space = false;
                }
                out.push_str(t.text());
            }
        }
    };
    if let Some(h) = head {
        push(&h, &mut out);
        out.push(' ');
    }
    push(node, &mut out);
    out.trim_end().to_string()
}

/// Classifies the lines of a text by its tokens: a line with a significant
/// token is code, one with a comment only is a comment line, the rest are
/// blank.
pub fn count_lines(
    text: &str,
    tokens: impl Iterator<Item = (abap_syntax::Span, LineClass)>,
) -> Lines {
    let index = abap_syntax::LineIndex::new(text);
    let n = index.line_count();
    let mut class = vec![0u8; n];
    for (span, c) in tokens {
        let rank = match c {
            LineClass::Space => continue,
            LineClass::Comment => 1,
            LineClass::Code => 2,
        };
        let first = index.line_of(span.start);
        let last = index.line_of(span.end.saturating_sub(1).max(span.start));
        for l in class.iter_mut().take(last + 1).skip(first) {
            *l = (*l).max(rank);
        }
    }
    // a final line break does not start a line of its own
    let n = if text.ends_with('\n') { n - 1 } else { n };
    let mut lines = Lines::default();
    for c in class.iter().take(n) {
        match c {
            2 => lines.code += 1,
            1 => lines.comment += 1,
            _ => lines.blank += 1,
        }
    }
    lines
}

/// What a token makes of its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineClass {
    Space,
    Comment,
    Code,
}

/// The documented list of kinds (`docs/model/statement-kinds.md`): kind
/// and syntax node, as a Markdown table.
pub fn kind_table() -> String {
    let mut rows: Vec<(String, String)> = K::ALL
        .iter()
        .filter(|k| k.is_statement() && **k != K::EmptyStmt)
        .map(|k| {
            let node = format!("{k:?}");
            let kind = match k {
                K::UnknownStmt => "Unknown".to_string(),
                K::MethodStmt => "MethodImplementation".to_string(),
                _ => node.strip_suffix("Stmt").unwrap_or(&node).to_string(),
            };
            (kind, format!("`{node}`"))
        })
        .collect();
    rows.push((
        "SelectLoop".to_string(),
        "`SelectStmt` that opens a `SelectBlock`".to_string(),
    ));
    rows.sort();
    let mut out = String::from("| Kind | Syntax node |\n|---|---|\n");
    for (kind, node) in rows {
        out.push_str(&format!("| `{kind}` | {node} |\n"));
    }
    out
}
