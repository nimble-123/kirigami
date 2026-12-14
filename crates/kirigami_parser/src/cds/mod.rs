//! The parser for the CDS family: data definitions (DDLS), metadata
//! extensions (DDLX), access controls (DCL), behavior definitions (BDEF) and
//! service definitions (SRVD).
//!
//! One recursive-descent parser serves all five languages:
//!
//! - **Annotations** `@Name.path: value` (and `@<…` after an element) with
//!   arrays and objects as values, wherever they occur.
//! - **Definitions** `define …`, `extend …`, `annotate …`: the node kind
//!   follows from the leading words ([`SyntaxKind::ViewEntityDef`],
//!   [`SyntaxKind::BehaviorDef`], …), then the name, the header, the block and
//!   (for views) the clauses after the block.
//! - **DDLS headers:** parameters, `as select from`, `as projection on`,
//!   joins, associations and compositions with cardinality and `on`
//!   condition.
//! - **Elements** of DDLS and DDLX blocks: annotations, `key`, an expression
//!   with alias, a type, a redirection or an association.
//! - **Statements** of BDEF, SRVD and DCL: words and groups up to `;` or up to
//!   and including a nested block; `where` conditions are parsed.
//! - **Expressions and conditions:** paths with filters, parameters,
//!   literals, function calls with named arguments, `case`, `cast`,
//!   arithmetic, comparisons, `is null`, `between`, `like`, `and`, `or`,
//!   `not`.
//!
//! Constructs without a dedicated structure are kept as words and
//! bracketed [`SyntaxKind::Group`]s, so that valid but unusual syntax does not
//! produce errors. Errors are reported for unbalanced brackets, malformed
//! annotations and broken expressions in known places.

pub mod ast;
mod kind;
mod parser;

pub use abap_syntax::cds::Dialect;
pub use kind::{Cds, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::SyntaxError;
use crate::event::{self, Piece};
use abap_syntax::cds::{self as lexer, TokenKind as L};
use abap_syntax::{SourceText, TokenKind as _};
use parser::{Parser, Tok};
use rowan::GreenNode;

/// The result of parsing a CDS source: a lossless syntax tree and the
/// syntax errors found while lexing and parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parse {
    green: GreenNode,
    errors: Vec<SyntaxError>,
}

impl Parse {
    /// The root node, of kind [`SyntaxKind::SourceFile`].
    pub fn syntax(&self) -> SyntaxNode {
        SyntaxNode::new_root(self.green.clone())
    }

    pub fn green(&self) -> &GreenNode {
        &self.green
    }

    /// The typed view of the root node.
    pub fn source_file(&self) -> ast::SourceFile {
        ast::SourceFile::from_root(self.syntax())
    }

    /// Syntax errors, sorted by position.
    pub fn errors(&self) -> &[SyntaxError] {
        &self.errors
    }
}

/// Parses a source of the CDS family. Never fails; see [`Parse::errors`].
pub fn parse(src: &SourceText, dialect: Dialect) -> Parse {
    let text = src.text();
    let lexed = lexer::lex(src, dialect);
    let pieces: Vec<Piece> = lexed
        .tokens
        .iter()
        .map(|t| Piece {
            kind: t.kind as u16,
            span: t.span,
        })
        .collect();
    let mut toks = Vec::with_capacity(lexed.tokens.len());
    let mut after_trivia = true;
    for t in &lexed.tokens {
        if t.kind.is_trivia() {
            after_trivia = true;
            continue;
        }
        toks.push(Tok {
            kind: t.kind,
            span: t.span,
            glued: !after_trivia,
        });
        after_trivia = false;
    }
    let mut p = Parser::new(text, &toks, dialect);
    p.source();
    let trivia = event::TriviaKinds {
        whitespace: L::Whitespace as u16,
        comments: &[L::LineComment as u16, L::BlockComment as u16],
    };
    let green = event::build(
        text,
        &pieces,
        &p.events,
        SyntaxKind::SourceFile as u16,
        &trivia,
    );
    let mut errors: Vec<SyntaxError> = lexed
        .errors
        .iter()
        .map(|e| SyntaxError::new(e.to_string(), e.span))
        .collect();
    errors.extend(p.errors);
    errors.sort_by_key(|e| (e.span.start, e.span.end));
    Parse { green, errors }
}
