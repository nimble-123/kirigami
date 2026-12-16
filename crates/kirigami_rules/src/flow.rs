//! Data flow in one procedure (`METHOD`, `FORM`, `FUNCTION`): its
//! statements with their blocks and loops, and the local variables with
//! where they are read and written. Follows abaplint's
//! `_procedure_analysis`, shared by the rules that remove redundant code
//! around local variables.

use crate::rules::prefer_inline::{Use, token_at, use_of};
use abap_syntax::Span;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::info::FileInfo;
use kirigami_semantic::symbols::{Decl, DeclKind, Owner};
use std::collections::HashMap;

/// How a statement uses a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The value is read, or used to reach a referenced object.
    Read,
    /// The variable itself is changed.
    Write,
    /// Address taken, field symbol binding, a type reference, dynamic, or
    /// a statement not known to only read its operands.
    Escape,
}

#[derive(Debug, Clone)]
pub struct Occurrence {
    pub token: SyntaxToken,
    /// The index of the statement in [`Procedure::statements`].
    pub statement: usize,
    pub kind: Kind,
}

/// A statement of the procedure.
#[derive(Debug, Clone)]
pub struct StatementInfo {
    pub node: SyntaxNode,
    /// The innermost `Body` the statement is in: for `IF`, `ELSEIF` and
    /// `ENDIF` the one around the `IF` block.
    pub block: Option<SyntaxNode>,
    /// The `Body` nodes from the procedure down to `block`.
    pub block_path: Vec<SyntaxNode>,
    /// The innermost structure that can run the statement repeatedly.
    pub loop_: Option<SyntaxNode>,
    /// A direct statement of its block, not the head or end of a block.
    pub simple: bool,
}

/// A local variable of the procedure: `DATA` or an inline declaration.
#[derive(Debug, Clone)]
pub struct Variable<'a> {
    pub decl: &'a Decl,
    /// The declaring statement.
    pub declaration: usize,
    /// `DATA(x)`
    pub inline: bool,
    /// The references in source order, without the declaration.
    pub occurrences: Vec<Occurrence>,
}

impl Variable<'_> {
    pub fn escapes(&self) -> bool {
        self.occurrences.iter().any(|o| o.kind == Kind::Escape)
    }

    pub fn writes(&self) -> impl Iterator<Item = &Occurrence> {
        self.occurrences.iter().filter(|o| o.kind == Kind::Write)
    }

    pub fn reads(&self) -> impl Iterator<Item = &Occurrence> {
        self.occurrences.iter().filter(|o| o.kind == Kind::Read)
    }
}

pub struct Procedure<'a> {
    pub block: SyntaxNode,
    pub statements: Vec<StatementInfo>,
    index: HashMap<SyntaxNode, usize>,
    /// No dynamic parts, includes, test seams, enhancements or native SQL.
    pub supported: bool,
    pub locals: Vec<Variable<'a>>,
}

/// The loop blocks, as abaplint's loop structures.
fn is_loop(node: &SyntaxNode) -> bool {
    match node.kind() {
        K::LoopBlock
        | K::DoBlock
        | K::WhileBlock
        | K::SelectBlock
        | K::WithBlock
        | K::ProvideBlock => true,
        // RETRY, RESUME and CATCH BEFORE UNWIND jump back into the TRY
        K::TryBlock => node.descendants().any(|n| {
            matches!(n.kind(), K::RetryStmt | K::ResumeStmt)
                || (n.kind() == K::CatchStmt && keyword(&n, "UNWIND"))
        }),
        _ => false,
    }
}

pub fn keyword(node: &SyntaxNode, word: &str) -> bool {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// Statements whose data reads only read the value.
fn reading(kind: K) -> bool {
    matches!(
        kind,
        K::AssignmentStmt
            | K::MoveStmt
            | K::CallStmt
            | K::CallMethodStmt
            | K::IfStmt
            | K::ElseIfStmt
            | K::CaseStmt
            | K::WhenStmt
            | K::WhileStmt
            | K::CheckStmt
            | K::AssertStmt
            | K::AppendStmt
            | K::InsertInternalStmt
            | K::ModifyInternalStmt
            | K::DeleteInternalStmt
            | K::ReadTableStmt
            | K::LoopStmt
            | K::CreateObjectStmt
            | K::RaiseExceptionStmt
            | K::MessageStmt
            | K::ConcatenateStmt
            | K::SplitStmt
            | K::CondenseStmt
            | K::TranslateStmt
            | K::ReplaceStmt
            | K::FindStmt
            | K::SelectStmt
            | K::DoStmt
            | K::WriteStmt
            | K::CollectStmt
            | K::DescribeStmt
            | K::ShiftStmt
            | K::ReturnStmt
            | K::ClearStmt
            | K::SortStmt
            | K::InsertDatabaseStmt
            | K::ModifyDatabaseStmt
            | K::UpdateDatabaseStmt
            | K::DeleteDatabaseStmt
    )
}

impl<'a> Procedure<'a> {
    /// The procedures of a file.
    pub fn all(file: &SourceFile, info: &'a FileInfo) -> Vec<Procedure<'a>> {
        file.syntax()
            .descendants()
            .filter(|n| matches!(n.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock))
            .map(|b| Procedure::new(file, b, info))
            .collect()
    }

    pub fn new(file: &SourceFile, block: SyntaxNode, info: &'a FileInfo) -> Procedure<'a> {
        let mut statements = Vec::new();
        walk(&block, &block, &mut Vec::new(), None, &mut statements);
        let index: HashMap<SyntaxNode, usize> = statements
            .iter()
            .enumerate()
            .map(|(i, s)| (s.node.clone(), i))
            .collect();
        let supported = !block.descendants().any(|n| {
            matches!(
                n.kind(),
                K::IncludeStmt
                    | K::ExecSqlBlock
                    | K::ExecSqlStmt
                    | K::TestSeamBlock
                    | K::TestInjectionBlock
                    | K::EnhancementBlock
                    | K::EnhancementSectionBlock
                    | K::Dynamic
            )
        });
        let mut p = Procedure {
            block,
            statements,
            index,
            supported,
            locals: Vec::new(),
        };
        if supported {
            p.locals = p.find_locals(file, info);
        }
        p
    }

    pub fn index_of(&self, node: &SyntaxNode) -> Option<usize> {
        self.index.get(node).copied()
    }

    /// The statement containing a token.
    pub fn statement_of(&self, token: &SyntaxToken) -> Option<usize> {
        token
            .parent_ancestors()
            .find(|a| a.kind().is_statement() && self.index.contains_key(a))
            .and_then(|a| self.index_of(&a))
    }

    fn contains(&self, offset: u32) -> bool {
        let r = self.block.text_range();
        u32::from(r.start()) <= offset && offset < u32::from(r.end())
    }

    fn find_locals(&self, file: &SourceFile, info: &'a FileInfo) -> Vec<Variable<'a>> {
        let mut out = Vec::new();
        // the identifiers by name, without components
        let mut names: HashMap<String, usize> = HashMap::new();
        let mut prev: Option<SyntaxToken> = None;
        for t in self
            .block
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
        {
            let component = prev
                .as_ref()
                .is_some_and(|p| matches!(p.text(), "-" | "->" | "=>" | "~"))
                && prev
                    .as_ref()
                    .is_some_and(|p| p.text_range().end() == t.text_range().start());
            // abaplint's lexer reads keywords as identifiers too: `DATA type TYPE i.`
            if matches!(t.kind(), K::Ident | K::Keyword) && !component {
                *names
                    .entry(t.text().trim_start_matches('!').to_ascii_uppercase())
                    .or_default() += 1;
            }
            prev = Some(t);
        }
        for d in &info.symbols.decls {
            if d.owner != Owner::Local || !self.contains(d.span.start) {
                continue;
            }
            let inline = match d.kind {
                DeclKind::Data => false,
                DeclKind::Inline => true,
                _ => continue,
            };
            let Some(token) = token_at(file, d.span) else {
                continue;
            };
            let Some(declaration) = self.statement_of(&token) else {
                continue;
            };
            if inline {
                // `DATA(x)`, not `FINAL(x)` or `FIELD-SYMBOL(<x>)`
                let is_data = token
                    .parent()
                    .and_then(|p| p.first_token())
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("DATA"));
                if !is_data {
                    continue;
                }
            } else if !self.statements[declaration].simple {
                continue;
            }
            // all identifiers of that name are understood
            if names.get(&d.name).copied().unwrap_or(0) != d.refs.len() + 1 {
                continue;
            }
            let mut occurrences = Vec::new();
            for span in &d.refs {
                let Some(t) = token_at(file, *span) else {
                    continue;
                };
                let Some(i) = self.statement_of(&t) else {
                    continue;
                };
                let kind = self.classify(&t, i);
                occurrences.push(Occurrence {
                    token: t,
                    statement: i,
                    kind,
                });
            }
            occurrences.sort_by_key(|o| o.token.text_range().start());
            out.push(Variable {
                decl: d,
                declaration,
                inline,
                occurrences,
            });
        }
        out
    }

    /// The identifiers of a name in the procedure, without components,
    /// classified like the references of a local variable.
    pub fn name_occurrences(&self, name: &str) -> Vec<Occurrence> {
        let mut out = Vec::new();
        let mut prev: Option<SyntaxToken> = None;
        for t in self
            .block
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
        {
            let component = prev.as_ref().is_some_and(|p| {
                matches!(p.text(), "-" | "->" | "=>" | "~")
                    && p.text_range().end() == t.text_range().start()
            });
            if t.kind() == K::Ident
                && !component
                && t.text().trim_start_matches('!').eq_ignore_ascii_case(name)
                && let Some(i) = self.statement_of(&t)
            {
                let kind = self.classify(&t, i);
                out.push(Occurrence {
                    token: t.clone(),
                    statement: i,
                    kind,
                });
            }
            prev = Some(t);
        }
        out
    }

    /// The next statement that runs after statement `i` in its block,
    /// skipping declarations.
    pub fn next_executed(&self, i: usize) -> Option<usize> {
        let block = &self.statements[i].block;
        for (j, s) in self.statements.iter().enumerate().skip(i + 1) {
            if &s.block != block {
                return None;
            }
            let declaration = matches!(
                s.node.kind(),
                K::DataStmt | K::TypesStmt | K::ConstantsStmt | K::FieldSymbolStmt
            );
            if !(s.simple && declaration) {
                return Some(j);
            }
        }
        None
    }

    fn classify(&self, token: &SyntaxToken, i: usize) -> Kind {
        let node = &self.statements[i].node;
        let Some(stmt) = Statement::cast(node.clone()) else {
            return Kind::Escape;
        };
        if token
            .parent_ancestors()
            .take_while(|a| a != node)
            .any(|a| a.kind() == K::Dynamic)
        {
            return Kind::Escape;
        }
        let next = next_significant(token);
        if next.as_ref().is_some_and(|t| t.text() == "->") {
            return Kind::Read;
        }
        if statement_targets(node)
            .iter()
            .any(|n| n.first_token().is_some_and(|t| &t == token))
        {
            return Kind::Write;
        }
        // the target of CREATE OBJECT / CREATE DATA
        if matches!(node.kind(), K::CreateObjectStmt | K::CreateDataStmt)
            && node
                .children()
                .find(|n| n.kind() == K::PathExpr)
                .and_then(|n| n.first_token())
                .is_some_and(|t| &t == token)
        {
            return Kind::Write;
        }
        match use_of(token, &stmt) {
            Use::Type => return Kind::Escape,
            Use::Write => return Kind::Write,
            Use::Read => {}
        }
        let words = crate::util::concat_upper(&stmt);
        let ref_constructor = token.parent_ancestors().take_while(|a| a != node).any(|a| {
            a.kind() == K::ConstructorExpr
                && a.first_token()
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("REF"))
        });
        if !reading(node.kind())
            || words.contains(" ASSIGNING ")
            || (node.kind() == K::AssignStmt)
            || words.contains("REFERENCE INTO")
            || ref_constructor
        {
            return Kind::Escape;
        }
        Kind::Read
    }

    pub fn loop_of(&self, i: usize) -> Option<&SyntaxNode> {
        self.statements[i].loop_.as_ref()
    }

    /// `first` runs before `second` on every path that reaches `second`
    /// within one iteration.
    pub fn dominates(&self, first: usize, second: usize) -> bool {
        let (a, b) = (&self.statements[first], &self.statements[second]);
        match &a.block {
            Some(block) => first < second && b.block_path.contains(block),
            None => false,
        }
    }

    pub fn same_loop(&self, first: usize, second: usize) -> bool {
        self.statements[first].loop_ == self.statements[second].loop_
    }

    /// The statements strictly between two direct statements of the same
    /// block, `None` if one of them is not a direct statement of it.
    pub fn straight_between(&self, first: usize, second: usize) -> Option<std::ops::Range<usize>> {
        let (a, b) = (&self.statements[first], &self.statements[second]);
        if a.block.is_none() || a.block != b.block || first >= second {
            return None;
        }
        for s in &self.statements[first + 1..second] {
            if s.block != a.block || !s.simple {
                return None;
            }
        }
        Some(first + 1..second)
    }
}

pub fn next_significant(token: &SyntaxToken) -> Option<SyntaxToken> {
    let mut next = token.next_token();
    while let Some(t) = &next {
        if !t.kind().is_trivia() {
            return next;
        }
        next = t.next_token();
    }
    None
}

fn walk(
    node: &SyntaxNode,
    procedure: &SyntaxNode,
    path: &mut Vec<SyntaxNode>,
    loop_: Option<SyntaxNode>,
    out: &mut Vec<StatementInfo>,
) {
    let body = node.kind() == K::Body;
    if body {
        path.push(node.clone());
    }
    let loop_ = if node != procedure && is_loop(node) {
        Some(node.clone())
    } else {
        loop_
    };
    for c in node.children() {
        if c.kind().is_statement() {
            out.push(StatementInfo {
                node: c.clone(),
                block: path.last().cloned(),
                block_path: path.clone(),
                loop_: loop_.clone(),
                simple: body
                    || (node.kind() == K::ChainStmt
                        && node.parent().is_some_and(|p| p.kind() == K::Body)),
            });
        } else {
            walk(&c, procedure, path, loop_.clone(), out);
        }
    }
    if body {
        path.pop();
    }
}

/// abaplint analyses an object only without syntax errors, macros and
/// unknown statements.
pub fn object_supported(cx: &crate::Context<'_>) -> bool {
    let registry = cx.registry;
    if cx.file.name.is_some_and(|n| n.object_type == "PROG")
        && !registry
            .include_graph()
            .mains(cx.file.id)
            .contains(&cx.file.id)
    {
        return false;
    }
    let view = crate::unused::View::new(registry, cx.file.id);
    if view.has_syntax_errors() {
        return false;
    }
    let files: Vec<_> = match registry.object_of(cx.file.id) {
        Some(o) => registry.files_of(o).map(|(f, _)| f).collect(),
        None => vec![cx.file.id],
    };
    files.iter().all(|f| {
        let i = registry.info(*f);
        i.macros.is_empty() && i.macro_calls.is_empty()
    })
}

/// `DATA x TYPE …` without `VALUE`.
pub fn plain_data(node: &SyntaxNode) -> bool {
    node.kind() == K::DataStmt
        && !node
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE"))
}

/// `CLEAR x.` (or a part `x` of `CLEAR: x, y.`) without pragmas or `WITH`:
/// the token of `x`.
pub fn plain_clear(node: &SyntaxNode) -> Option<SyntaxToken> {
    let stmt = Statement::cast(node.clone())?;
    if node.kind() != K::ClearStmt || !stmt.pragmas().is_empty() {
        return None;
    }
    let tokens = stmt.tokens();
    (tokens.len() == 2 && tokens[1].kind() == K::Ident).then(|| tokens[1].clone())
}

/// `DATA(x) = VALUE t( ).` with an explicit type and nothing in the
/// parentheses.
pub fn initial_value_declaration(node: &SyntaxNode) -> bool {
    let Some(stmt) = Statement::cast(node.clone()) else {
        return false;
    };
    if node.kind() != K::AssignmentStmt || stmt.chain().is_some() || !stmt.pragmas().is_empty() {
        return false;
    }
    let children: Vec<SyntaxNode> = node.children().collect();
    let [target, source] = children.as_slice() else {
        return false;
    };
    if target.kind() != K::InlineDecl || source.kind() != K::ConstructorExpr {
        return false;
    }
    let tokens: Vec<String> = source
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    tokens.len() == 4
        && tokens[0] == "VALUE"
        && tokens[1] != "#"
        && tokens[2] == "("
        && tokens[3] == ")"
}

/// How the declaration makes a variable initial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Initial {
    /// `DATA x TYPE …`: initial when the procedure starts.
    Data,
    /// `DATA(x) = VALUE t( ).`: initial each time it runs.
    Value,
}

pub fn initial_declaration(p: &Procedure<'_>, v: &Variable<'_>) -> Option<Initial> {
    let node = &p.statements[v.declaration].node;
    if !v.inline {
        return plain_data(node).then_some(Initial::Data);
    }
    initial_value_declaration(node).then_some(Initial::Value)
}

/// The variable is initial at statement `at`, its first reference.
pub fn initial_at_first_reference(p: &Procedure<'_>, v: &Variable<'_>, at: usize) -> bool {
    let no_loop = p.loop_of(v.declaration).is_none() && p.loop_of(at).is_none();
    match initial_declaration(p, v) {
        Some(Initial::Data) => no_loop,
        Some(Initial::Value) => {
            no_loop || (p.dominates(v.declaration, at) && p.same_loop(v.declaration, at))
        }
        None => false,
    }
}

/// `target = source.` or `target ?= source.` without chain or pragmas:
/// target, operator and source.
pub fn plain_move(node: &SyntaxNode) -> Option<(SyntaxNode, String, SyntaxNode)> {
    let stmt = Statement::cast(node.clone())?;
    if node.kind() != K::AssignmentStmt || stmt.chain().is_some() || !stmt.pragmas().is_empty() {
        return None;
    }
    let mut target = None;
    let mut operator = None;
    let mut source = None;
    for e in node.children_with_tokens() {
        match e {
            NodeOrToken::Node(n) if target.is_none() => target = Some(n),
            NodeOrToken::Node(n) if source.is_none() => source = Some(n),
            NodeOrToken::Node(_) => return None,
            NodeOrToken::Token(t) if t.kind() == K::Operator && operator.is_none() => {
                operator = Some(t.text().to_string())
            }
            _ => {}
        }
    }
    let operator = operator.filter(|o| o == "=" || o == "?=")?;
    Some((target?, operator, source?))
}

/// The source is one field: its token.
pub fn single_field(source: &SyntaxNode) -> Option<SyntaxToken> {
    if source.kind() != K::PathExpr {
        return None;
    }
    let mut tokens = source
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia());
    let first = tokens.next()?;
    (tokens.next().is_none() && first.kind() == K::Ident).then_some(first)
}

/// A plain target: a variable, field symbol, attribute or component chain
/// (`a-b`, `a->b`, `c=>a`), no inline declaration, offset, table
/// expression or `->*`.
pub fn plain_target(target: &SyntaxNode) -> bool {
    if target.kind() != K::PathExpr {
        return false;
    }
    let mut expect_name = true;
    for e in target
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
    {
        match e {
            NodeOrToken::Token(t) if expect_name && t.kind() == K::Ident => expect_name = false,
            NodeOrToken::Token(t) if !expect_name && matches!(t.text(), "-" | "->" | "=>") => {
                expect_name = true
            }
            _ => return false,
        }
    }
    !expect_name
}

pub fn is_reference(t: &kirigami_semantic::types::Type) -> bool {
    matches!(
        t,
        kirigami_semantic::types::Type::ObjectRef(_) | kirigami_semantic::types::Type::DataRef(_)
    )
}

/// The same runtime type, so assignments between them never convert.
pub fn identical_types(
    a: &kirigami_semantic::types::Type,
    b: &kirigami_semantic::types::Type,
) -> bool {
    use kirigami_semantic::types::Type;
    if a.is_void()
        || b.is_void()
        || a.is_unknown()
        || b.is_unknown()
        || a.is_generic()
        || b.is_generic()
    {
        return false;
    }
    match (a, b) {
        (Type::Structure(_), Type::Structure(_)) | (Type::Table(_), Type::Table(_)) => {
            a.qualified_name().is_some() && a.qualified_name() == b.qualified_name()
        }
        (Type::Structure(_) | Type::Table(_), _) | (_, Type::Structure(_) | Type::Table(_)) => {
            false
        }
        (Type::ObjectRef(x), Type::ObjectRef(y)) => x.eq_ignore_ascii_case(y),
        _ => a == b,
    }
}

/// `IF`/`ELSEIF` with a single comparison: `x IS [NOT] INITIAL`,
/// `x IS [NOT] BOUND` or `a = b`/`a <> b`.
pub enum Predicate {
    Initial {
        left: SyntaxNode,
        negated: bool,
    },
    Bound {
        left: SyntaxNode,
        negated: bool,
    },
    Equal {
        left: SyntaxNode,
        right: SyntaxNode,
        negated: bool,
    },
}

/// Strips `NOT`s: the comparison and whether it is negated.
pub fn strip_not(mut node: SyntaxNode) -> (SyntaxNode, bool) {
    let mut negated = false;
    while node.kind() == K::NotExpr {
        let Some(inner) = node.children().next() else {
            break;
        };
        negated = !negated;
        node = inner;
    }
    (node, negated)
}

/// A comparison `a op b` with `NOT`s in front: left, operator in upper
/// case, right and negation.
pub fn split_comparison(node: &SyntaxNode) -> Option<(SyntaxNode, String, SyntaxNode, bool)> {
    let (compare, negated) = strip_not(node.clone());
    if compare.kind() != K::ComparisonExpr {
        return None;
    }
    let mut nodes = Vec::new();
    let mut words = Vec::new();
    for e in compare
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
    {
        match e {
            NodeOrToken::Node(n) => nodes.push(n),
            NodeOrToken::Token(t) => words.push(t.text().to_ascii_uppercase()),
        }
    }
    let ([left, right], [operator]) = (nodes.as_slice(), words.as_slice()) else {
        return None;
    };
    let nodes_before = compare.children().next();
    // the operator stands between the operands
    if nodes_before.as_ref() != Some(left) {
        return None;
    }
    Some((left.clone(), operator.clone(), right.clone(), negated))
}

pub fn simple_predicate(statement: &SyntaxNode) -> Option<Predicate> {
    if !matches!(statement.kind(), K::IfStmt | K::ElseIfStmt)
        || Statement::cast(statement.clone()).is_none_or(|s| s.chain().is_some())
    {
        return None;
    }
    let mut conditions = statement.children();
    let cond = conditions.next()?;
    if conditions.next().is_some() {
        return None;
    }
    let (compare, negated) = strip_not(cond);
    if compare.kind() != K::ComparisonExpr {
        return None;
    }
    if let Some((left, operator, right, neg)) = split_comparison(&compare) {
        if !matches!(operator.as_str(), "=" | "EQ" | "<>" | "NE") {
            return None;
        }
        return Some(Predicate::Equal {
            left,
            right,
            negated: negated != (neg != matches!(operator.as_str(), "<>" | "NE")),
        });
    }
    let mut nodes = compare.children();
    let left = nodes.next()?;
    if nodes.next().is_some() {
        return None;
    }
    let words: Vec<String> = compare
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["IS", "INITIAL"] => Some(Predicate::Initial { left, negated }),
        ["IS", "NOT", "INITIAL"] => Some(Predicate::Initial {
            left,
            negated: !negated,
        }),
        ["IS", "BOUND"] => Some(Predicate::Bound { left, negated }),
        ["IS", "NOT", "BOUND"] => Some(Predicate::Bound {
            left,
            negated: !negated,
        }),
        _ => None,
    }
}

/// The `IF` block of an `IF` or `ELSEIF` statement.
pub fn if_structure(statement: &SyntaxNode) -> Option<SyntaxNode> {
    let mut parent = statement.parent()?;
    if statement.kind() == K::ElseIfStmt {
        parent = parent.parent()?;
    }
    (parent.kind() == K::IfBlock).then_some(parent)
}

/// A branch of an `IF` block: its head statement and body.
pub struct Branch {
    pub statement: SyntaxNode,
    pub body: Option<SyntaxNode>,
}

pub fn if_branches(block: &SyntaxNode) -> Option<Vec<Branch>> {
    let mut branches: Vec<Branch> = Vec::new();
    for child in block.children() {
        match child.kind() {
            K::IfStmt => branches.push(Branch {
                statement: child,
                body: None,
            }),
            K::Body => {
                if branches.len() != 1 {
                    return None;
                }
                branches[0].body = Some(child);
            }
            K::ElseIfClause | K::ElseClause => {
                let statement = child.children().find(|n| n.kind().is_statement())?;
                let body = child.children().find(|n| n.kind() == K::Body);
                branches.push(Branch { statement, body });
            }
            _ => {}
        }
    }
    (!branches.is_empty()).then_some(branches)
}

/// The local declarations in `span` are not referenced outside it.
pub fn self_contained(info: &FileInfo, span: Span) -> bool {
    let inside = |s: &Span| s.start >= span.start && s.end <= span.end;
    info.symbols
        .decls
        .iter()
        .filter(|d| d.owner == Owner::Local && inside(&d.span))
        .all(|d| d.refs.iter().all(inside))
}

fn span_of(node: &SyntaxNode) -> Span {
    crate::util::node_span(node)
}

/// Removes the branches of an `IF` block that a decided condition never
/// runs: `value` is the result of the condition of `decided`.
pub fn fold_if(
    text: &str,
    info: &FileInfo,
    block: &SyntaxNode,
    decided: &SyntaxNode,
    value: bool,
) -> Option<Vec<crate::TextEdit>> {
    use crate::TextEdit;
    use crate::util::{delete_statement, token_span};
    let branches = if_branches(block)?;
    let end_if = block.children().find(|n| n.kind() == K::EndIfStmt)?;
    let k = branches.iter().position(|b| &b.statement == decided)?;
    let chained = |n: &SyntaxNode| Statement::cast(n.clone()).is_some_and(|s| s.chain().is_some());
    if branches[k].statement.kind() == K::ElseStmt
        || block
            .children()
            .any(|c| c.kind().is_statement() && chained(&c))
        || branches.iter().any(|b| chained(&b.statement))
        || chained(&end_if)
    {
        return None;
    }
    let last_of = |i: usize| -> SyntaxNode {
        branches[i]
            .body
            .as_ref()
            .and_then(|b| b.descendants().filter(|n| n.kind().is_statement()).last())
            .unwrap_or_else(|| branches[i].statement.clone())
    };
    let region = |a: &SyntaxNode, b: &SyntaxNode| Span::new(span_of(a).start, span_of(b).end);
    let dead = |from: usize, to: usize| {
        self_contained(info, region(&branches[from].statement, &last_of(to)))
    };
    let last = branches.len() - 1;
    let mut edits = Vec::new();
    if value {
        if k < last && !dead(k + 1, last) {
            return None;
        }
        if k == 0 {
            edits.push(delete_statement(text, span_of(&branches[0].statement)));
            edits.push(if k < last {
                delete_statement(text, region(&branches[k + 1].statement, &end_if))
            } else {
                delete_statement(text, span_of(&end_if))
            });
        } else {
            edits.push(TextEdit::replace(span_of(decided), "ELSE.".to_string()));
            if k < last {
                edits.push(delete_statement(
                    text,
                    region(&branches[k + 1].statement, &last_of(last)),
                ));
            }
        }
    } else {
        if !dead(k, k) {
            return None;
        }
        if k == 0 {
            if last == 0 {
                edits.push(delete_statement(
                    text,
                    region(&branches[0].statement, &end_if),
                ));
            } else {
                edits.push(delete_statement(
                    text,
                    region(&branches[0].statement, &last_of(0)),
                ));
                let next = &branches[1].statement;
                if next.kind() == K::ElseIfStmt {
                    let first = next.first_token()?;
                    edits.push(TextEdit::replace(token_span(&first), "IF".to_string()));
                } else {
                    edits.push(delete_statement(text, span_of(next)));
                    edits.push(delete_statement(text, span_of(&end_if)));
                }
            }
        } else {
            edits.push(delete_statement(
                text,
                region(&branches[k].statement, &last_of(k)),
            ));
        }
    }
    Some(edits)
}

/// A folded `IF`: findings in an `IF` block that another finding folds get
/// no fix.
pub struct FoldCandidate {
    pub structure: SyntaxNode,
    pub statement: SyntaxNode,
    pub message: String,
    pub edits: Vec<crate::TextEdit>,
}

/// The findings of fold candidates, with fixes only for the outermost.
pub fn fold_findings(
    candidates: Vec<FoldCandidate>,
) -> Vec<(Span, String, Option<Vec<crate::TextEdit>>)> {
    let contains = |outer: &SyntaxNode, inner: &SyntaxNode| {
        let (o, i) = (outer.text_range(), inner.text_range());
        o.start() <= i.start() && i.end() <= o.end()
    };
    let nested: Vec<bool> = candidates
        .iter()
        .enumerate()
        .map(|(index, c)| {
            candidates.iter().enumerate().any(|(other_index, o)| {
                if o.structure == c.structure {
                    other_index < index
                } else {
                    contains(&o.structure, &c.structure)
                }
            })
        })
        .collect();
    candidates
        .into_iter()
        .zip(nested)
        .map(|(c, nested)| {
            (
                span_of(&c.statement),
                c.message,
                (!nested).then_some(c.edits),
            )
        })
        .collect()
}

/// The operands that statements with several or positional targets write,
/// beyond what [`crate::util::write_targets`] finds: `SPLIT ... INTO a b`,
/// `FIND ... SUBMATCHES`, `REPLACE ... IN v`, `CONDENSE v`, `SORT itab`,
/// `DESCRIBE ... LINES l`, `INSERT ... INTO TABLE itab` and the like.
pub fn statement_targets(node: &SyntaxNode) -> Vec<SyntaxNode> {
    // the operands with the keywords before them, most recent last
    let mut operands: Vec<(SyntaxNode, Vec<String>)> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    for e in node
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
    {
        match e {
            NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                words.push(t.text().to_ascii_uppercase())
            }
            NodeOrToken::Token(_) => {}
            NodeOrToken::Node(n) => {
                if matches!(n.kind(), K::PathExpr | K::InlineDecl) {
                    operands.push((n, words.clone()));
                } else {
                    words.push(String::new());
                }
            }
        }
    }
    let ends =
        |w: &[String], tail: &[&str]| w.len() >= tail.len() && w[w.len() - tail.len()..] == *tail;
    let first = || {
        operands
            .first()
            .map(|o| o.0.clone())
            .into_iter()
            .collect::<Vec<_>>()
    };
    // all operands from a keyword on
    let after_word = |word: &str| -> Vec<SyntaxNode> {
        operands
            .iter()
            .filter(|(_, w)| w.iter().any(|x| x == word))
            .map(|(n, _)| n.clone())
            .collect()
    };
    let right_after = |tails: &[&[&str]]| -> Vec<SyntaxNode> {
        let mut out = Vec::new();
        let mut seen = 0;
        for (n, w) in &operands {
            // only the first operand after the keywords
            let fresh = w.len() > seen;
            seen = w.len();
            if fresh && tails.iter().any(|t| ends(w, t)) {
                out.push(n.clone());
            }
        }
        out
    };
    match node.kind() {
        K::SplitStmt | K::CollectStmt | K::InsertInternalStmt => after_word("INTO"),
        K::CondenseStmt
        | K::TranslateStmt
        | K::ShiftStmt
        | K::SortStmt
        | K::DeleteInternalStmt
        | K::ModifyInternalStmt => first(),
        K::WriteStmt => right_after(&[&["TO"]]),
        K::FindStmt => {
            let mut out = after_word("SUBMATCHES");
            out.extend(right_after(&[
                &["MATCH", "COUNT"],
                &["MATCH", "OFFSET"],
                &["MATCH", "LENGTH"],
                &["MATCH", "LINE"],
                &["RESULTS"],
            ]));
            out
        }
        K::ReplaceStmt => {
            let section = node
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .filter(|t| t.kind() == K::Keyword)
                .nth(1)
                .is_some_and(|t| t.text().eq_ignore_ascii_case("SECTION"));
            let mut tails: Vec<&[&str]> = vec![
                &["IN"],
                &["IN", "TABLE"],
                &["INTO"],
                &["REPLACEMENT", "COUNT"],
                &["REPLACEMENT", "OFFSET"],
                &["REPLACEMENT", "LENGTH"],
                &["REPLACEMENT", "LINE"],
                &["RESULTS"],
            ];
            if section {
                tails.push(&["OF"]);
            }
            right_after(&tails)
        }
        K::ConvertStmt => operands
            .iter()
            .filter(|(_, w)| {
                w.iter().any(|x| x == "INTO")
                    && w.last()
                        .is_some_and(|x| matches!(x.as_str(), "DATE" | "TIME" | "STAMP"))
            })
            .map(|(n, _)| n.clone())
            .collect(),
        K::ReadEntitiesStmt | K::ModifyEntitiesStmt | K::CommitEntitiesStmt => right_after(&[
            &["RESULT"],
            &["LINK"],
            &["FAILED"],
            &["REPORTED"],
            &["MAPPED"],
        ]),
        K::DescribeStmt => right_after(&[
            &["LINES"],
            &["OCCURS"],
            &["KIND"],
            &["LENGTH"],
            &["TYPE"],
            &["COMPONENTS"],
            &["DECIMALS"],
            &["OUTPUT-LENGTH"],
            &["MASK"],
            &["HELP-ID"],
            &["INTO"],
        ]),
        _ => Vec::new(),
    }
}
