//! Error-tolerant parsers with a lossless syntax tree for ABAP and the CDS
//! family, built on [`rowan`].
//!
//! - [`abap::parse`] parses an ABAP source into statements, chained
//!   statements and blocks; every statement is split into keywords, names
//!   and expressions by the grammar of its statement kind.
//! - [`cds::parse`] parses a source of the CDS family (DDLS, DDLX, DCL, BDEF,
//!   SRVD) into annotations, definitions, elements, statements and
//!   expressions.
//!
//! Both parsers never fail. The tree always covers the whole source exactly
//! once, including whitespace, comments and pragmas, so `tree.to_string()`
//! gives back the (normalized) source. Problems are reported as
//! [`SyntaxError`]s next to the tree, and the parts that could not be parsed
//! are kept in error nodes.

pub mod abap;
pub mod cds;
mod event;

use abap_syntax::Span;
use std::fmt;

pub use rowan::{NodeOrToken, TextRange, TextSize, WalkEvent};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// A syntax error: what is wrong and where, as a byte range of the
/// normalized source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SyntaxError {
    pub message: String,
    pub span: Span,
}

impl SyntaxError {
    pub(crate) fn new(message: impl Into<String>, span: Span) -> SyntaxError {
        SyntaxError {
            message: message.into(),
            span,
        }
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Converts a rowan range to a [`Span`].
pub fn span_of(range: TextRange) -> Span {
    Span::new(range.start().into(), range.end().into())
}

/// Renders a tree for tests and debugging: one line per node and token,
/// indented by depth, tokens with their text. Whitespace and line breaks
/// are left out when `trivia` is false.
pub fn debug_tree<L: rowan::Language>(node: &rowan::SyntaxNode<L>, trivia: bool) -> String
where
    L::Kind: fmt::Debug,
{
    let mut out = String::new();
    let mut depth = 0usize;
    for event in node.preorder_with_tokens() {
        match event {
            WalkEvent::Enter(rowan::NodeOrToken::Node(n)) => {
                out.push_str(&"  ".repeat(depth));
                out.push_str(&format!("{:?}\n", n.kind()));
                depth += 1;
            }
            WalkEvent::Leave(rowan::NodeOrToken::Node(_)) => depth = depth.saturating_sub(1),
            WalkEvent::Enter(rowan::NodeOrToken::Token(t)) => {
                let text = t.text();
                if !trivia && text.trim().is_empty() {
                    continue;
                }
                out.push_str(&"  ".repeat(depth));
                out.push_str(&format!("{:?} {:?}\n", t.kind(), text));
            }
            WalkEvent::Leave(rowan::NodeOrToken::Token(_)) => {}
        }
    }
    out
}
