//! Typings as written in declarations (`TYPE …`, `LIKE …`), before they
//! are resolved to [`crate::types::Type`].

use crate::types::{TableKey, TableKind};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};

/// A typing as written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeRef {
    /// `TYPE name [LENGTH n] [DECIMALS d]`; the name in upper case without
    /// blanks, such as `I`, `ZCL_A=>TY`, `ZTAB-FIELD`.
    Type {
        name: String,
        length: Option<u32>,
        decimals: Option<u32>,
    },
    /// `LIKE x`, the data object in upper case without blanks.
    Like(String),
    /// `TYPE|LIKE LINE OF …`
    LineOf(Box<TypeRef>),
    /// `TYPE|LIKE REF TO …`
    RefTo(Box<TypeRef>),
    /// `TYPE|LIKE … TABLE OF …` and `RANGE OF`.
    Table {
        row: Box<TypeRef>,
        kind: TableKind,
        key: TableKey,
        range: bool,
        header_line: bool,
    },
    /// A table without row type (`TYPE STANDARD TABLE`).
    GenericTable(TableKind),
    /// `BEGIN OF … END OF`.
    Structure(Vec<StructPart>),
    /// No typing: `c` of the length given, 1 by default.
    Default { length: Option<u32> },
    /// `BEGIN OF ENUM`, the name of the enumerated type.
    Enum(String),
    /// What cannot be read.
    Unknown,
}

/// A part of a structure.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StructPart {
    /// A component, the name in upper case.
    Component(String, TypeRef),
    /// `INCLUDE TYPE|STRUCTURE …` with an optional suffix (`RENAMING WITH
    /// SUFFIX`) and group (`AS name`).
    Include {
        typing: TypeRef,
        suffix: String,
        group: Option<String>,
    },
}

fn significant(e: &NodeOrToken<SyntaxNode, SyntaxToken>) -> bool {
    !e.kind().is_trivia() && e.kind() != K::Pragma
}

fn compact(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia() && t.kind() != K::Pragma)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// A number token, or a literal of one.
fn element_number(e: &kirigami_parser::abap::SyntaxElement) -> Option<u32> {
    match e {
        NodeOrToken::Token(t) => number(t),
        NodeOrToken::Node(n) if n.kind() == K::Literal => n
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| !t.kind().is_trivia())
            .as_ref()
            .and_then(number),
        NodeOrToken::Node(_) => None,
    }
}

fn number(t: &SyntaxToken) -> Option<u32> {
    t.text().trim_matches('\'').trim().parse().ok()
}

/// The table key of a `TableKey` node.
fn table_key(node: Option<&SyntaxNode>) -> TableKey {
    let Some(node) = node else {
        return TableKey::Default;
    };
    let words: Vec<String> = node
        .children_with_tokens()
        .filter(significant)
        .filter_map(NodeOrToken::into_token)
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    let has = |w: &str| words.iter().any(|x| x == w);
    if has("EMPTY") {
        return TableKey::Empty;
    }
    if has("DEFAULT") {
        return TableKey::Default;
    }
    let unique = has("UNIQUE");
    // the components of the primary key: after the first KEY, up to a
    // secondary key
    let mut names = Vec::new();
    let mut seen_key = false;
    let mut alias = false;
    for (i, w) in words.iter().enumerate() {
        // `ALIAS name` names the key, not a component
        if std::mem::take(&mut alias) {
            continue;
        }
        if w == "ALIAS" {
            alias = true;
            continue;
        }
        if w == "KEY" {
            if seen_key {
                break;
            }
            seen_key = true;
            // `KEY primary_key COMPONENTS a b` names the primary key
            if words.get(i + 2).is_some_and(|c| c == "COMPONENTS") {
                continue;
            }
            continue;
        }
        if !seen_key || matches!(w.as_str(), "COMPONENTS" | "PRIMARY_KEY" | "ALIAS" | "WITH") {
            if w == "WITH" && seen_key {
                break;
            }
            continue;
        }
        if matches!(w.as_str(), "UNIQUE" | "NON-UNIQUE" | "SORTED" | "HASHED") {
            break;
        }
        names.push(w.clone());
    }
    if names.len() == 1 && names[0] == "TABLE_LINE" {
        return TableKey::TableLine { unique };
    }
    if names.is_empty() {
        return TableKey::Default;
    }
    TableKey::Components { unique, names }
}

/// The typing of a `TypeSpec` node after `TYPE` (`like` false) or `LIKE`.
pub fn of_type_spec(spec: &SyntaxNode, like: bool) -> TypeRef {
    let parts: Vec<_> = spec.children_with_tokens().filter(significant).collect();
    let words: Vec<String> = parts
        .iter()
        .filter_map(|e| e.as_token())
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    let target = parts
        .iter()
        .find_map(|e| e.as_node())
        .filter(|n| matches!(n.kind(), K::TypeName | K::PathExpr));
    let named = |n: &SyntaxNode| -> TypeRef {
        if like || n.kind() == K::PathExpr {
            TypeRef::Like(compact(n))
        } else {
            TypeRef::Type {
                name: compact(n),
                length: None,
                decimals: None,
            }
        }
    };
    let has = |w: &str| words.iter().any(|x| x == w);
    let position = |w: &str| words.iter().position(|x| x == w);
    // `TABLE OF REF TO x` is a table
    let table_first = matches!((position("TABLE"), position("REF")), (Some(t), Some(r)) if t < r);
    if has("REF") && has("TO") && !table_first {
        return match target {
            Some(t) => TypeRef::RefTo(Box::new(named(t))),
            None => TypeRef::Unknown,
        };
    }
    if has("LINE") && has("OF") && !has("TABLE") {
        return match target {
            Some(t) => TypeRef::LineOf(Box::new(named(t))),
            None => TypeRef::Unknown,
        };
    }
    if has("RANGE") {
        return match target {
            Some(t) => TypeRef::Table {
                row: Box::new(named(t)),
                kind: TableKind::Standard,
                key: TableKey::Default,
                range: true,
                header_line: false,
            },
            None => TypeRef::Unknown,
        };
    }
    if has("OCCURS")
        && let Some(t) = target
    {
        return TypeRef::Table {
            row: Box::new(named(t)),
            kind: TableKind::Standard,
            key: TableKey::Default,
            range: false,
            header_line: has("HEADER"),
        };
    }
    if has("TABLE") {
        let kind = if has("SORTED") {
            TableKind::Sorted
        } else if has("HASHED") {
            TableKind::Hashed
        } else if has("INDEX") {
            TableKind::Index
        } else if has("ANY") {
            TableKind::Any
        } else {
            TableKind::Standard
        };
        let key_node = spec.children().find(|n| n.kind() == K::TableKey);
        let header_line = has("HEADER");
        return match target {
            Some(t) if has("OF") => {
                // `TYPE TABLE OF REF TO x`
                let row = if words.iter().skip_while(|w| *w != "OF").any(|w| w == "REF") {
                    TypeRef::RefTo(Box::new(named(t)))
                } else {
                    named(t)
                };
                TypeRef::Table {
                    row: Box::new(row),
                    kind,
                    key: table_key(key_node.as_ref()),
                    range: false,
                    header_line,
                }
            }
            _ => TypeRef::GenericTable(kind),
        };
    }
    match target {
        Some(t) => named(t),
        None => TypeRef::Unknown,
    }
}

/// The typing of a declaration (`Declaration`, `Parameter` or a
/// `PARAMETERS` statement): the `TypeSpec` after `TYPE` or `LIKE`, with
/// `LENGTH`, `DECIMALS` and a length in parentheses.
pub fn of_declaration(node: &SyntaxNode) -> TypeRef {
    let parts: Vec<_> = node.children_with_tokens().filter(significant).collect();
    let mut typing: Option<TypeRef> = None;
    let mut length: Option<u32> = None;
    let mut decimals: Option<u32> = None;
    let mut i = 0;
    while i < parts.len() {
        match &parts[i] {
            NodeOrToken::Token(t) if t.kind() == K::LParen => {
                // `name(10)`
                if let Some(n) = parts.get(i + 1).and_then(element_number) {
                    length = Some(n);
                }
            }
            NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                let w = t.text().to_ascii_uppercase();
                match w.as_str() {
                    "TYPE" | "LIKE" => {
                        if let Some(spec) = parts.get(i + 1).and_then(|e| e.as_node()) {
                            typing = Some(match spec.kind() {
                                K::TypeSpec => of_type_spec(spec, w == "LIKE"),
                                K::TypeName => TypeRef::Type {
                                    name: compact(spec),
                                    length: None,
                                    decimals: None,
                                },
                                K::PathExpr => TypeRef::Like(compact(spec)),
                                _ => TypeRef::Unknown,
                            });
                        }
                    }
                    "STRUCTURE" => {
                        if let Some(spec) = parts.get(i + 1).and_then(|e| e.as_node()) {
                            typing = Some(TypeRef::Type {
                                name: compact(spec),
                                length: None,
                                decimals: None,
                            });
                        }
                    }
                    "LENGTH" => {
                        length = parts
                            .get(i + 1)
                            .and_then(element_number)
                            .or(length);
                    }
                    "DECIMALS" => {
                        decimals = parts.get(i + 1).and_then(element_number);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        i += 1;
    }
    match typing {
        Some(TypeRef::Type { name, .. }) => TypeRef::Type {
            name,
            length,
            decimals,
        },
        Some(t) => t,
        None => TypeRef::Default { length },
    }
}

/// The typing after the name of a `RETURNING VALUE(r)` parameter in a
/// `METHODS` statement: the `TypeSpec` after the next `TYPE` or `LIKE`.
pub fn of_returning(stmt: &SyntaxNode, name: &SyntaxToken) -> TypeRef {
    let mut after = false;
    let mut keyword: Option<String> = None;
    for e in stmt.children_with_tokens().filter(significant) {
        match e {
            NodeOrToken::Token(t) if &t == name => after = true,
            NodeOrToken::Token(t) if after && t.kind() == K::Keyword => {
                let w = t.text().to_ascii_uppercase();
                if w == "TYPE" || w == "LIKE" {
                    keyword = Some(w);
                } else if keyword.is_none() && w != "VALUE" {
                    // RAISING and the like before any typing
                    if !matches!(w.as_str(), "(" | ")") {
                        return TypeRef::Unknown;
                    }
                }
            }
            NodeOrToken::Node(n) if after && keyword.is_some() => {
                return match n.kind() {
                    K::TypeSpec => of_type_spec(&n, keyword.as_deref() == Some("LIKE")),
                    _ => TypeRef::Unknown,
                };
            }
            _ => {}
        }
    }
    TypeRef::Unknown
}
