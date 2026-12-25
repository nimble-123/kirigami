//! A typed view of the ABAP syntax tree for rules.
//!
//! Every type wraps a [`SyntaxNode`] of known kinds and offers accessors, so
//! that rules work with statements, blocks, names and conditions instead of
//! raw tokens. Nothing is copied: the wrappers are cheap handles into the
//! tree, and [`AstNode::syntax`] always leads back to it.
//!
//! - [`SourceFile::statements`] yields every statement in source order,
//!   the parts of a chained statement included.
//! - [`Statement`] knows its chain head ([`Statement::head`]), so a part of
//!   `DATA: a TYPE i, b TYPE i.` reads like the written-out statement.
//! - [`Block`] gives opening and closing statement, body and clauses.

use super::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use rowan::{NodeOrToken, TextRange};

/// A typed wrapper around a syntax node.
pub trait AstNode: Sized {
    /// Whether a node of `kind` can be wrapped.
    fn can_cast(kind: K) -> bool;
    /// Wraps `node` if its kind fits.
    fn cast(node: SyntaxNode) -> Option<Self>;
    /// The wrapped node.
    fn syntax(&self) -> &SyntaxNode;

    /// The range of the node without leading and trailing trivia.
    fn trimmed_range(&self) -> TextRange {
        trimmed_range(self.syntax())
    }
}

macro_rules! ast_node {
    ($(#[$m:meta])* $name:ident, $($kind:ident)|+) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(SyntaxNode);

        impl AstNode for $name {
            fn can_cast(kind: K) -> bool {
                matches!(kind, $(K::$kind)|+)
            }
            fn cast(node: SyntaxNode) -> Option<Self> {
                Self::can_cast(node.kind()).then(|| $name(node))
            }
            fn syntax(&self) -> &SyntaxNode {
                &self.0
            }
        }
    };
}

ast_node!(
    /// The root of an ABAP source.
    SourceFile,
    SourceFile
);
ast_node!(
    /// A chained statement `HEAD: part, part.`.
    ChainStmt,
    ChainStmt
);
ast_node!(
    /// A data declaration in `DATA`, `TYPES`, `CONSTANTS`, `STATICS`, … .
    Declaration,
    Declaration
);

/// Any statement node: a single statement or a part of a chained statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Statement(SyntaxNode);

impl AstNode for Statement {
    fn can_cast(kind: K) -> bool {
        kind.is_statement()
    }
    fn cast(node: SyntaxNode) -> Option<Self> {
        Self::can_cast(node.kind()).then(|| Statement(node))
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

/// A block such as `IF … ENDIF` or `METHOD … ENDMETHOD`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Block(SyntaxNode);

impl AstNode for Block {
    fn can_cast(kind: K) -> bool {
        kind.is_block()
    }
    fn cast(node: SyntaxNode) -> Option<Self> {
        Self::can_cast(node.kind()).then(|| Block(node))
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

/// A clause of a block: `ELSEIF`, `ELSE`, `WHEN`, `CATCH`, `CLEANUP`, a
/// class section.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Clause(SyntaxNode);

impl AstNode for Clause {
    fn can_cast(kind: K) -> bool {
        kind.is_clause()
    }
    fn cast(node: SyntaxNode) -> Option<Self> {
        Self::can_cast(node.kind()).then(|| Clause(node))
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

/// A logical expression: a comparison, `NOT`, `AND`/`OR` or a parenthesized
/// condition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Condition(SyntaxNode);

impl AstNode for Condition {
    fn can_cast(kind: K) -> bool {
        matches!(kind, K::ComparisonExpr | K::LogicalExpr | K::NotExpr)
    }
    fn cast(node: SyntaxNode) -> Option<Self> {
        Self::can_cast(node.kind()).then(|| Condition(node))
    }
    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl SourceFile {
    pub(crate) fn from_root(root: SyntaxNode) -> SourceFile {
        SourceFile(root)
    }

    /// Every statement in source order. A chained statement yields its
    /// parts, not the chain node.
    pub fn statements(&self) -> impl Iterator<Item = Statement> + use<> {
        structure(&self.0).filter_map(Statement::cast)
    }

    /// Every block, outer blocks before inner ones.
    pub fn blocks(&self) -> impl Iterator<Item = Block> + use<> {
        structure(&self.0).filter_map(Block::cast)
    }

    /// Every comment token: `*` lines, `"` comments, ABAP Doc and pseudo
    /// comments.
    pub fn comments(&self) -> impl Iterator<Item = SyntaxToken> + use<> {
        self.0
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| t.kind().is_comment())
    }
}

impl ChainStmt {
    pub fn head(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() == K::ChainHead)
    }

    /// The parts, one statement each.
    pub fn parts(&self) -> impl Iterator<Item = Statement> + use<> {
        self.0.children().filter_map(Statement::cast)
    }
}

impl Statement {
    pub fn kind(&self) -> K {
        self.0.kind()
    }

    /// The chained statement this statement is a part of.
    pub fn chain(&self) -> Option<ChainStmt> {
        self.0.parent().and_then(ChainStmt::cast)
    }

    /// The shared head of the chained statement this statement is a part
    /// of (`DATA` in `DATA: a TYPE i, b TYPE i.`).
    pub fn head(&self) -> Option<SyntaxNode> {
        self.chain().and_then(|c| c.head())
    }

    /// The significant tokens as if the statement were written out: the
    /// chain head, then the statement's own tokens. Trivia, pragmas and
    /// opaque bodies are left out, so is the period.
    pub fn tokens(&self) -> Vec<SyntaxToken> {
        let significant = |t: &SyntaxToken| {
            !t.kind().is_trivia() && !matches!(t.kind(), K::Pragma | K::Opaque | K::Period)
        };
        let mut out: Vec<SyntaxToken> = self
            .head()
            .into_iter()
            .flat_map(|h| tokens_of(&h))
            .filter(significant)
            .collect();
        out.extend(tokens_of(&self.0).filter(significant));
        out
    }

    /// The first significant token as written out (the chain head's for a
    /// chain part), without collecting the others.
    pub fn first_token(&self) -> Option<SyntaxToken> {
        let significant = |t: &SyntaxToken| {
            !t.kind().is_trivia() && !matches!(t.kind(), K::Pragma | K::Opaque | K::Period)
        };
        self.head()
            .into_iter()
            .flat_map(|h| tokens_of(&h))
            .chain(tokens_of(&self.0))
            .find(significant)
    }

    /// The leading keywords, upper case and separated by one blank:
    /// `"CLASS"`, `"READ TABLE"`, `"METHODS"`.
    pub fn keywords(&self) -> String {
        let mut out = String::new();
        for t in self.tokens() {
            if t.kind() != K::Keyword {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&t.text().to_ascii_uppercase());
        }
        out
    }

    /// The name the statement declares or opens: the first `Name` node,
    /// else the first identifier directly in the statement or in its first
    /// declaration (`zcl_a` in `CLASS zcl_a DEFINITION`, `run` in `METHOD
    /// run`, `s` in `DATA BEGIN OF s`).
    pub fn name(&self) -> Option<String> {
        if let Some(n) = self.0.children().find(|n| n.kind() == K::Name) {
            return Some(n.text().to_string());
        }
        let direct = |n: &SyntaxNode| {
            n.children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|t| t.kind() == K::Ident)
                .map(|t| t.text().to_string())
        };
        direct(&self.0).or_else(|| {
            self.0
                .children()
                .find(|n| n.kind() == K::Declaration)
                .and_then(|d| direct(&d))
        })
    }

    /// The comments inside the statement, its end-of-line comment included.
    pub fn comments(&self) -> Vec<SyntaxToken> {
        tokens_of(&self.0)
            .filter(|t| t.kind().is_comment())
            .collect()
    }

    /// The pragmas (`##NEEDED`) of the statement; with a chain, also those
    /// of its head. A pragma standing before the statement, after the end
    /// of the previous one, belongs to it as well (for a chain, to its first
    /// part), as in abaplint.
    pub fn pragmas(&self) -> Vec<SyntaxToken> {
        let mut out = self.leading_pragmas();
        out.extend(
            self.head()
                .into_iter()
                .flat_map(|h| tokens_of(&h))
                .filter(|t| t.kind() == K::Pragma)
                .collect::<Vec<_>>(),
        );
        // a pragma between the head and the colon (`DATA ##NEEDED: a, b.`)
        if let Some(chain) = self.chain() {
            out.extend(
                chain
                    .syntax()
                    .children_with_tokens()
                    .take_while(|e| e.kind() != K::Colon)
                    .filter_map(|e| e.into_token())
                    .filter(|t| t.kind() == K::Pragma),
            );
        }
        out.extend(tokens_of(&self.0).filter(|t| t.kind() == K::Pragma));
        // a pragma behind the last token of a chain part (`b TYPE i ##NEEDED.`)
        if self.chain().is_some() {
            let mut next = self.0.next_sibling_or_token();
            while let Some(e) = next {
                if matches!(e.kind(), K::Comma | K::Period) || e.as_node().is_some() {
                    break;
                }
                if let Some(t) = e.as_token().filter(|t| t.kind() == K::Pragma) {
                    out.push(t.clone());
                }
                next = e.next_sibling_or_token();
            }
        }
        out
    }

    fn leading_pragmas(&self) -> Vec<SyntaxToken> {
        // `##NO_TEXT.` alone: the pragma is all of the empty statement
        if self.0.kind() == K::EmptyStmt {
            return Vec::new();
        }
        let start = match self.chain() {
            Some(chain) => {
                if chain.parts().next().is_some_and(|p| p.0 != self.0) {
                    return Vec::new();
                }
                chain.syntax().clone()
            }
            None => self.0.clone(),
        };
        let mut out = Vec::new();
        let mut prev = start.first_token().and_then(|t| t.prev_token());
        while let Some(t) = prev {
            if t.kind() == K::Pragma {
                out.push(t.clone());
            } else if !t.kind().is_trivia() {
                break;
            }
            prev = t.prev_token();
        }
        out.reverse();
        out
    }

    /// Pseudo comments (`"#EC NEEDED`) of the statement.
    pub fn pseudo_comments(&self) -> Vec<SyntaxToken> {
        tokens_of(&self.0)
            .filter(|t| t.kind() == K::PseudoComment)
            .collect()
    }

    /// The outermost conditions of the statement (`IF`, `ELSEIF`, `WHILE`,
    /// `CHECK`, `WHERE` of `LOOP`, …), not the conditions nested in them.
    pub fn conditions(&self) -> Vec<Condition> {
        let mut out = Vec::new();
        let mut stack: Vec<SyntaxNode> = self.0.children().collect();
        stack.reverse();
        while let Some(n) = stack.pop() {
            if let Some(c) = Condition::cast(n.clone()) {
                out.push(c);
                continue;
            }
            let mut children: Vec<SyntaxNode> = n.children().collect();
            children.reverse();
            stack.extend(children);
        }
        out
    }

    /// The period that ends the statement, or the chain's period for its
    /// last part.
    pub fn period(&self) -> Option<SyntaxToken> {
        let own = tokens_of(&self.0).find(|t| t.kind() == K::Period);
        own.or_else(|| {
            let chain = self.chain()?;
            let last = chain.parts().last()?;
            if last != *self {
                return None;
            }
            tokens_of(chain.syntax()).find(|t| t.kind() == K::Period)
        })
    }

    /// The block this statement opens, continues or closes.
    pub fn block(&self) -> Option<Block> {
        let parent = self.0.parent()?;
        let parent = if parent.kind().is_clause() {
            parent.parent()?
        } else {
            parent
        };
        Block::cast(parent)
    }

    /// The innermost block whose body or clause contains the statement
    /// (for `a = 1.` inside `IF … ENDIF` the `IF` block).
    pub fn enclosing_block(&self) -> Option<Block> {
        let own = self.block();
        self.0
            .ancestors()
            .skip(1)
            .filter_map(Block::cast)
            .find(|b| Some(b) != own.as_ref())
    }

    /// Whether the statement contains an error node, or is a statement
    /// whose kind could not be decided.
    pub fn has_error(&self) -> bool {
        self.kind() == K::UnknownStmt || self.0.descendants().any(|n| n.kind() == K::Error)
    }
}

impl Block {
    pub fn kind(&self) -> K {
        self.0.kind()
    }

    /// The opening statement (`IF`, `METHOD`, `CLASS … DEFINITION`).
    pub fn opener(&self) -> Option<Statement> {
        self.0.children().find_map(Statement::cast)
    }

    /// The closing statement, if the block has one (`ENDIF`).
    pub fn closer(&self) -> Option<Statement> {
        let last = self.0.children().filter_map(Statement::cast).last()?;
        (Some(&last) != self.opener().as_ref()).then_some(last)
    }

    /// The body after the opening statement.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() == K::Body)
    }

    /// The statements directly in the body, blocks counted by their opener.
    pub fn body_statements(&self) -> Vec<Statement> {
        self.body()
            .map(|b| direct_statements(&b))
            .unwrap_or_default()
    }

    pub fn clauses(&self) -> impl Iterator<Item = Clause> + use<> {
        self.0.children().filter_map(Clause::cast)
    }

    /// The name of the opening statement (`run` for `METHOD run.`).
    pub fn name(&self) -> Option<String> {
        self.opener()?.name()
    }

    /// The enclosing block.
    pub fn parent_block(&self) -> Option<Block> {
        self.0.ancestors().skip(1).find_map(Block::cast)
    }
}

impl Clause {
    pub fn kind(&self) -> K {
        self.0.kind()
    }

    /// The statement that starts the clause (`ELSE`, `WHEN …`).
    pub fn opener(&self) -> Option<Statement> {
        self.0.children().find_map(Statement::cast)
    }

    pub fn body(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() == K::Body)
    }

    pub fn body_statements(&self) -> Vec<Statement> {
        self.body()
            .map(|b| direct_statements(&b))
            .unwrap_or_default()
    }
}

impl Condition {
    pub fn kind(&self) -> K {
        self.0.kind()
    }

    /// The operator: `=`, `EQ`, `IS INITIAL`, `AND`, `NOT`, … in upper case.
    pub fn operator(&self) -> String {
        let mut out = String::new();
        for t in self
            .0
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| matches!(t.kind(), K::Operator | K::Keyword))
        {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&t.text().to_ascii_uppercase());
        }
        out
    }

    /// The operands or sub-conditions.
    pub fn operands(&self) -> impl Iterator<Item = SyntaxNode> + use<> {
        self.0.children()
    }
}

impl Declaration {
    /// The declared name, or the structure name after `BEGIN OF`/`END OF`.
    pub fn name(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == K::Ident)
    }

    fn starts_with(&self, word: &str) -> bool {
        self.0
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| !t.kind().is_trivia())
            .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
    }

    /// `BEGIN OF name`.
    pub fn is_begin(&self) -> bool {
        self.starts_with("BEGIN")
    }

    /// `END OF name`.
    pub fn is_end(&self) -> bool {
        self.starts_with("END")
    }
}

/// The nodes under `node` in preorder, without the insides of statements:
/// blocks, bodies, clauses, chains and statements. Statements do not nest,
/// so this finds every statement and block without visiting expressions.
pub fn structure(node: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> + use<> {
    let mut walk = node.preorder();
    std::iter::from_fn(move || {
        loop {
            match walk.next()? {
                rowan::WalkEvent::Enter(n) => {
                    if n.kind().is_statement() {
                        walk.skip_subtree();
                    }
                    return Some(n);
                }
                rowan::WalkEvent::Leave(_) => {}
            }
        }
    })
}

fn tokens_of(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
}

/// The statements directly in `body`: single statements, chain parts and
/// the openers of nested blocks.
fn direct_statements(body: &SyntaxNode) -> Vec<Statement> {
    let mut out = Vec::new();
    for n in body.children() {
        if let Some(s) = Statement::cast(n.clone()) {
            out.push(s);
        } else if let Some(c) = ChainStmt::cast(n.clone()) {
            out.extend(c.parts());
        } else if let Some(b) = Block::cast(n) {
            out.extend(b.opener());
        }
    }
    out
}

/// The direct child tokens of a node that are no trivia.
pub fn direct_tokens(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
}

/// Whether a token is the keyword `word`, in any case.
pub fn is_keyword(t: &SyntaxToken, word: &str) -> bool {
    t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word)
}

/// The range of `node` without leading and trailing trivia.
pub fn trimmed_range(node: &SyntaxNode) -> TextRange {
    let range = node.text_range();
    let inside = |t: &SyntaxToken| range.contains_range(t.text_range());
    let mut first = node.first_token();
    while let Some(t) = first.as_ref().filter(|t| t.kind().is_trivia() && inside(t)) {
        first = t.next_token();
    }
    let Some(first) = first.filter(|t| inside(t) && !t.kind().is_trivia()) else {
        return range;
    };
    let mut last = node.last_token();
    while let Some(t) = last.as_ref().filter(|t| t.kind().is_trivia()) {
        last = t.prev_token();
    }
    let end = last.map_or(first.text_range().end(), |t| t.text_range().end());
    TextRange::new(
        first.text_range().start(),
        end.max(first.text_range().end()),
    )
}
