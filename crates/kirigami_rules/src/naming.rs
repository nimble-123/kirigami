//! What the naming rules share, like abaplint's `NamingRuleConfig` and
//! `NameValidator`.

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Whether a name must match the pattern or must not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PatternKind {
    #[default]
    Required,
    Forbidden,
}

/// A pattern compiled once, case insensitive like abaplint's; a pattern
/// that does not compile matches nothing.
#[derive(Debug, Default)]
pub struct Pattern(OnceLock<Option<Regex>>);

impl Clone for Pattern {
    fn clone(&self) -> Pattern {
        Pattern::default()
    }
}

impl Pattern {
    pub fn get(&self, source: &str) -> Option<&Regex> {
        self.0
            .get_or_init(|| {
                RegexBuilder::new(source)
                    .case_insensitive(true)
                    .build()
                    .ok()
            })
            .as_ref()
    }
}

/// The patterns of `ignorePatterns`, compiled once.
#[derive(Debug, Default)]
pub struct Patterns(OnceLock<Vec<Regex>>);

impl Clone for Patterns {
    fn clone(&self) -> Patterns {
        Patterns::default()
    }
}

impl Patterns {
    pub fn get(&self, sources: &[String]) -> &[Regex] {
        self.0.get_or_init(|| {
            sources
                .iter()
                .filter_map(|s| RegexBuilder::new(s).case_insensitive(true).build().ok())
                .collect()
        })
    }
}

/// abaplint's `NameValidator.violatesRule`: names in `ignore_names` (upper
/// case) and names matching an ignore pattern are fine.
pub fn violates(
    name: &str,
    pattern: Option<&Regex>,
    kind: PatternKind,
    ignore_names: &[String],
    ignore_patterns: &[Regex],
) -> bool {
    let upper = name.to_ascii_uppercase();
    if ignore_names.contains(&upper) {
        return false;
    }
    if ignore_patterns.iter().any(|p| p.is_match(name)) {
        return false;
    }
    let Some(pattern) = pattern else {
        return false;
    };
    match kind {
        PatternKind::Required => !pattern.is_match(name),
        PatternKind::Forbidden => pattern.is_match(name),
    }
}

/// The message of a naming finding: "<what> does not match pattern
/// <pattern>: <name>", or "must not match" for forbidden patterns.
pub fn message(what: &str, kind: PatternKind, pattern: &str, name: &str) -> String {
    match kind {
        PatternKind::Required => format!("{what} does not match pattern {pattern}: {name}"),
        PatternKind::Forbidden => format!("{what} must not match pattern {pattern}: {name}"),
    }
}

/// How a declaration in `DATA`, `TYPES`, `CONSTANTS` or `STATICS` relates
/// to a structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclShape {
    /// A plain declaration such as `DATA x TYPE i`.
    Plain,
    /// `BEGIN OF x`, or `BEGIN OF ENUM x`.
    Begin,
    /// `END OF x`, or `END OF ENUM x`.
    End,
    /// `INCLUDE TYPE …` and similar: declares no name.
    Other,
}

/// The shape and the name of the declaration of a statement, from its
/// `Declaration` node.
pub fn declaration(
    stmt: &kirigami_parser::abap::SyntaxNode,
) -> Option<(DeclShape, kirigami_parser::abap::SyntaxToken)> {
    use kirigami_parser::abap::SyntaxKind as K;
    let decl = stmt.children().find(|n| n.kind() == K::Declaration)?;
    let mut shape = DeclShape::Plain;
    for t in decl.children_with_tokens().filter_map(|e| e.into_token()) {
        match t.kind() {
            K::Ident => return Some((shape, t)),
            K::Keyword => {
                let word = t.text();
                if word.eq_ignore_ascii_case("BEGIN") {
                    shape = DeclShape::Begin;
                } else if word.eq_ignore_ascii_case("END") {
                    shape = DeclShape::End;
                } else if !["OF", "ENUM", "COMMON", "PART", "MESH"]
                    .iter()
                    .any(|w| word.eq_ignore_ascii_case(w))
                {
                    return None;
                }
            }
            _ => {}
        }
    }
    None
}
