//! Helpers shared by rules.

use abap_syntax::Span;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, Statement};
pub use kirigami_parser::abap::ast::{direct_tokens, is_keyword};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;

/// The span of a node without leading and trailing trivia.
pub fn node_span(node: &SyntaxNode) -> Span {
    span_of(kirigami_parser::abap::ast::trimmed_range(node))
}

pub fn token_span(token: &SyntaxToken) -> Span {
    span_of(token.text_range())
}

/// The span of a statement as abaplint reports it: from its first token
/// (for a part of a chained statement, the first token of the shared head)
/// to its last token.
pub fn statement_span(stmt: &Statement) -> Span {
    let own = node_span(stmt.syntax());
    match stmt.head() {
        Some(head) => Span::new(node_span(&head).start.min(own.start), own.end),
        None => own,
    }
}

/// The first significant token of a statement as written out (the chain
/// head's for a chain part).
pub fn first_token(stmt: &Statement) -> Option<SyntaxToken> {
    stmt.first_token()
}

/// The direct keyword tokens of a node, that is not those of nested nodes.
pub fn direct_keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// Whether the statement, written out, contains the keyword anywhere.
pub fn has_keyword(stmt: &Statement, word: &str) -> bool {
    stmt.tokens()
        .iter()
        .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// The significant tokens of a statement joined by one blank, upper case:
/// `"FREE MEMORY"`.
pub fn concat_upper(stmt: &Statement) -> String {
    let mut out = String::new();
    for t in stmt.tokens() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&t.text().to_ascii_uppercase());
    }
    out
}

/// The operands of a statement in order: its direct child nodes and the
/// direct tokens that are no keywords, operators, punctuation, trivia or
/// pragmas (`[1, a]` for `ADD 1 TO a.`).
pub fn operands(stmt: &Statement) -> Vec<kirigami_parser::abap::SyntaxElement> {
    stmt.syntax()
        .children_with_tokens()
        .filter(|e| match e {
            rowan::NodeOrToken::Node(_) => true,
            rowan::NodeOrToken::Token(t) => {
                let k = t.kind();
                !k.is_trivia()
                    && !matches!(
                        k,
                        K::Keyword
                            | K::Operator
                            | K::Period
                            | K::Comma
                            | K::Colon
                            | K::Pragma
                            | K::Opaque
                    )
            }
        })
        .collect()
}

/// The text of a node or token without surrounding trivia.
pub fn element_text<'t>(text: &'t str, e: &kirigami_parser::abap::SyntaxElement) -> &'t str {
    let span = match e {
        rowan::NodeOrToken::Node(n) => node_span(n),
        rowan::NodeOrToken::Token(t) => token_span(t),
    };
    span.text(text)
}

/// An edit that deletes a statement; with its line if nothing else is on
/// it.
pub fn delete_statement(text: &str, span: Span) -> crate::TextEdit {
    let (start, end) = (span.start as usize, span.end as usize);
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let before_blank = text[line_start..start].trim().is_empty();
    let after_blank = text[end..line_end].trim().is_empty();
    if before_blank && after_blank {
        let through = (line_end + 1).min(text.len());
        crate::TextEdit::delete(Span::new(line_start as u32, through as u32))
    } else {
        crate::TextEdit::delete(span)
    }
}

/// Reports the first syntax error of a CDS source as one finding on its
/// first line, as abaplint does: `"<label> parser error: <message> (line l,
/// column c)"`; also unreadable files of the accepted dialects.
pub fn report_cds_parse_error(
    cx: &mut crate::Context<'_>,
    label: &str,
    accept: fn(abap_syntax::cds::Dialect) -> bool,
) {
    use crate::Source;
    use kirigami_semantic::Language;
    let first_line = Span::new(0, cx.file.lines.line_range(0).end as u32);
    match cx.file.source {
        Source::Cds(parse, dialect) if accept(dialect) => {
            if let Some(e) = parse.errors().first() {
                let at = cx.file.lines.position(e.span.start);
                let message = format!(
                    "{label} parser error: {} (line {}, column {})",
                    e.message, at.line, at.column
                );
                cx.report(first_line, message);
            }
        }
        Source::Unreadable(e) => {
            let ours = cx
                .file
                .name
                .is_some_and(|n| matches!(n.language, Language::Cds(d) if accept(d)));
            if ours {
                cx.report(Span::empty(0), format!("Cannot read the file: {e}"));
            }
        }
        _ => {}
    }
}

/// Whether the file is ABAP with a syntax error (or not ABAP at all).
/// abaplint builds no structure for such files, so structure-based rules
/// skip them.
pub fn has_syntax_errors(cx: &crate::Context<'_>) -> bool {
    match cx.file.source {
        crate::Source::Abap(parse) => !parse.errors().is_empty(),
        _ => true,
    }
}

/// Whether the statement opens a loop: `LOOP`, `DO`, `WHILE`, a `SELECT`
/// loop, a `WITH` loop or `PROVIDE`.
pub fn starts_loop(stmt: &Statement) -> bool {
    match stmt.kind() {
        K::LoopStmt | K::LoopAtScreenStmt | K::DoStmt | K::WhileStmt | K::ProvideStmt => true,
        K::SelectStmt => stmt.block().is_some_and(|b| b.kind() == K::SelectBlock),
        K::WithStmt => stmt.block().is_some_and(|b| b.kind() == K::WithBlock),
        _ => false,
    }
}

/// Whether the statement closes a loop.
pub fn ends_loop(stmt: &Statement) -> bool {
    matches!(
        stmt.kind(),
        K::EndLoopStmt
            | K::EndDoStmt
            | K::EndWhileStmt
            | K::EndSelectStmt
            | K::EndWithStmt
            | K::EndProvideStmt
    )
}

/// The span of the first token of a statement as written out (the chain
/// head's for a chain part).
pub fn first_token_span(stmt: &Statement) -> Span {
    stmt.first_token()
        .map_or_else(|| node_span(stmt.syntax()), |t| token_span(&t))
}

/// The direct children of a node, nodes and tokens, that are no trivia.
pub fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect()
}

/// All tokens under a node that are no trivia; unlike [`node_tokens`] with
/// pragmas and verbatim text.
pub fn all_tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

/// The first token under a node that is no trivia.
pub fn first_significant_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
}

/// The first name token directly in a node.
pub fn name_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    direct_tokens(node).find(|t| t.kind() == K::Ident)
}

/// The direct tokens of a node in upper case.
pub fn direct_words(node: &SyntaxNode) -> Vec<String> {
    direct_tokens(node)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// The direct keywords of a node in upper case.
pub fn direct_keywords(node: &SyntaxNode) -> Vec<String> {
    direct_tokens(node)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// The text of a node in upper case, without any blanks and comments.
pub fn compact_upper(node: &SyntaxNode) -> String {
    all_tokens(node)
        .iter()
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// The text of a node in upper case, with one blank for each run of white
/// space.
pub fn spaced_upper(node: &SyntaxNode) -> String {
    node.text()
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

/// Whether an element is the keyword `word`, in any case.
pub fn is_word(e: &SyntaxElement, word: &str) -> bool {
    e.as_token().is_some_and(|t| is_keyword(t, word))
}

/// Whether the token at `i` is a component name (after `-`, `->`, `=>`).
pub fn is_component(tokens: &[SyntaxToken], i: usize) -> bool {
    i > 0 && matches!(tokens[i - 1].kind(), K::Dash | K::Selector)
}

/// Whether a node is a statement of a chain (`DATA: a, b.`).
pub fn chained(node: &SyntaxNode) -> bool {
    Statement::cast(node.clone()).is_some_and(|s| s.chain().is_some())
}

/// The span of a statement as [`statement_span`], of any other node as
/// [`node_span`].
pub fn statement_or_node_span(node: &SyntaxNode) -> Span {
    Statement::cast(node.clone()).map_or_else(|| node_span(node), |s| statement_span(&s))
}

/// The only operand inside parentheses.
pub fn parenthesized(node: &SyntaxNode) -> Option<SyntaxNode> {
    if !matches!(node.kind(), K::RowExpr | K::ParenExpr) {
        return None;
    }
    let mut inner = node.children();
    let first = inner.next()?;
    inner.next().is_none().then_some(first)
}

/// The class and the name of the method a method block implements, in
/// upper case.
pub fn method_name(block: &SyntaxNode) -> Option<(String, String)> {
    let name = block
        .children()
        .find(|n| n.kind() == K::MethodStmt)?
        .children()
        .find(|n| n.kind() == K::Name)?
        .text()
        .to_string()
        .trim()
        .to_ascii_uppercase();
    let class = block
        .ancestors()
        .find(|n| n.kind() == K::ClassImplementationBlock)?
        .children()
        .find(|n| n.kind() == K::ClassImplementationStmt)?;
    let class = name_token(&class)?.text().to_ascii_uppercase();
    Some((class, name))
}

/// The field symbol a target names: `<fs>` or `FIELD-SYMBOL(<fs>)`.
pub fn field_symbol(node: &SyntaxNode) -> Option<SyntaxToken> {
    if !matches!(node.kind(), K::PathExpr | K::InlineDecl) {
        return None;
    }
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident && t.text().starts_with('<'))
}

/// The field-symbol targets of a statement: after `TO` of `ASSIGN`, after
/// any `ASSIGNING`.
pub fn field_symbol_targets(stmt: &Statement) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut after = false;
    for e in stmt.syntax().descendants_with_tokens() {
        match e {
            NodeOrToken::Token(t) if !t.kind().is_trivia() => {
                let word = t.text();
                let to = word.eq_ignore_ascii_case("TO")
                    && stmt.kind() == K::AssignStmt
                    && t.parent().is_some_and(|p| &p == stmt.syntax());
                after = t.kind() == K::Keyword && (to || word.eq_ignore_ascii_case("ASSIGNING"));
            }
            NodeOrToken::Node(n) => {
                if after {
                    out.push(n);
                }
                after = false;
            }
            _ => {}
        }
    }
    out
}

/// Whether a statement has the keyword as a direct token.
pub fn has_direct_keyword(stmt: &Statement, word: &str) -> bool {
    direct_keyword(stmt.syntax(), word).is_some()
}

/// The nodes of `kind` under `root` that have no ancestor of the same
/// kind, like abaplint's `findAllStructures`, which does not look into a
/// match.
pub fn outermost(root: &SyntaxNode, kind: K) -> Vec<SyntaxNode> {
    let mut out = Vec::new();
    let mut walk = root.preorder();
    while let Some(event) = walk.next() {
        if let rowan::WalkEvent::Enter(n) = event {
            if n.kind() == kind {
                out.push(n);
                walk.skip_subtree();
            } else if n.kind().is_statement() {
                walk.skip_subtree();
            }
        }
    }
    out
}

/// The tokens of a statement as abaplint's `concatTokens` joins them: one
/// blank where the source has space between two tokens, none otherwise.
pub fn concat_tokens(stmt: &Statement) -> String {
    join_tokens(&stmt.tokens())
}

/// Tokens joined like [`concat_tokens`].
pub fn join_tokens(tokens: &[SyntaxToken]) -> String {
    let mut out = String::new();
    let mut prev_end = None;
    for t in tokens {
        let r = t.text_range();
        if prev_end.is_some_and(|e| r.start() > e) {
            out.push(' ');
        }
        out.push_str(t.text());
        prev_end = Some(r.end());
    }
    out
}

/// The significant tokens of a node, without trivia and pragmas.
pub fn node_tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia() && !matches!(t.kind(), K::Pragma | K::Opaque))
        .collect()
}

/// The text of a node joined like [`concat_tokens`].
pub fn concat_node(node: &SyntaxNode) -> String {
    join_tokens(&node_tokens(node))
}

/// The comment right after a statement, before any other statement, on the
/// same or a later line: what abaplint sees as the next statement if it is
/// a comment.
pub fn next_comment(stmt: &Statement) -> Option<SyntaxToken> {
    let last = stmt.period().or_else(|| stmt.syntax().last_token())?;
    let mut t = last.next_token();
    while let Some(tok) = t {
        match tok.kind() {
            K::Whitespace | K::Newline => t = tok.next_token(),
            k if k.is_comment() => return Some(tok),
            _ => return None,
        }
    }
    None
}

/// The definition of the global class of the file's object, if the file
/// belongs to a class pool.
pub fn global_class<'r>(cx: &crate::Context<'r>) -> Option<&'r kirigami_semantic::info::ClassDef> {
    let registry = cx.registry;
    let object = registry.object_of(cx.file.id)?;
    let obj = registry.object(object);
    if obj.object_type != "CLAS" {
        return None;
    }
    registry
        .files_of(object)
        .find_map(|(_, info)| info.class(&obj.name))
}

/// The definition of a global class of the run by name.
pub fn find_global_class<'r>(
    registry: &'r kirigami_semantic::Registry,
    name: &str,
) -> Option<&'r kirigami_semantic::info::ClassDef> {
    let object = registry.find("CLAS", name)?;
    registry
        .files_of(object)
        .find_map(|(_, info)| info.class(name))
}

/// Whether a class is an exception class, as abaplint decides it: its
/// topmost superclass known in the run is named `cx_…` (or `/ns/cx_…`).
pub fn is_exception_class(
    registry: &kirigami_semantic::Registry,
    def: &kirigami_semantic::info::ClassDef,
) -> bool {
    if def.name.is("CX_ROOT") {
        return true;
    }
    let Some(mut superclass) = def.superclass.clone() else {
        return false;
    };
    for _ in 0..10 {
        let Some(sup) = find_global_class(registry, &superclass) else {
            break;
        };
        match &sup.superclass {
            Some(s) => superclass = s.clone(),
            None => break,
        }
    }
    let lower = superclass.to_ascii_lowercase();
    let plain = lower.starts_with("cx_") || lower.get(1..).is_some_and(|r| r.starts_with("cx_"));
    let namespaced = lower.starts_with('/') && lower.get(2..).is_some_and(|r| r.contains("/cx_"));
    plain || namespaced
}

/// The comment after a statement on the same line.
pub fn trailing_comment(stmt: &Statement) -> Option<SyntaxToken> {
    let last = stmt.period().or_else(|| stmt.syntax().last_token())?;
    let mut t = last.next_token();
    while let Some(tok) = t {
        match tok.kind() {
            K::Whitespace => t = tok.next_token(),
            k if k.is_comment() => return Some(tok),
            _ => return None,
        }
    }
    None
}

/// A token of [`green_tokens`]: kind, start offset, text and the kind of
/// the node that holds it.
pub struct FlatToken<'t> {
    pub kind: K,
    pub start: u32,
    pub text: &'t str,
    pub parent: K,
}

/// Calls `f` for every token under `root` in order, on the green tree:
/// much cheaper than `descendants_with_tokens`, which builds a cursor for
/// every element. For rules that look at the token stream.
pub fn green_tokens(root: &SyntaxNode, mut f: impl FnMut(FlatToken<'_>)) {
    use kirigami_parser::abap::Abap;
    use rowan::{Language, NodeOrToken};
    fn walk(node: &rowan::GreenNodeData, offset: &mut u32, f: &mut dyn FnMut(FlatToken<'_>)) {
        let parent = Abap::kind_from_raw(node.kind());
        for child in node.children() {
            match child {
                NodeOrToken::Node(n) => walk(n, offset, f),
                NodeOrToken::Token(t) => {
                    let text = t.text();
                    f(FlatToken {
                        kind: Abap::kind_from_raw(t.kind()),
                        start: *offset,
                        text,
                        parent,
                    });
                    *offset += text.len() as u32;
                }
            }
        }
    }
    let mut offset: u32 = root.text_range().start().into();
    let green = root.green();
    walk(green, &mut offset, &mut f);
}

/// What [`opaque_tokens`] tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueKind {
    /// `.` or `,` on its own.
    Punctuation,
    Comment,
    Other,
}

/// The tokens of an opaque text (a macro body, an AMDP body) as abaplint's
/// lexer splits ABAP: words separated by whitespace, string literals,
/// comments, and `.` or `,` at the end of a word as tokens of their own.
/// Offsets are relative to the text.
pub fn opaque_tokens(text: &str) -> Vec<(usize, usize, OpaqueKind)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_start = true;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        let at_line_start = line_start;
        line_start = false;
        if c == b'"' || (c == b'*' && at_line_start && (start == 0 || bytes[start - 1] == b'\n')) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            out.push((start, i - start, OpaqueKind::Comment));
            continue;
        }
        // a word, with string literals inside
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            match bytes[i] {
                q @ (b'\'' | b'`' | b'|') => {
                    i += 1;
                    while i < bytes.len() && bytes[i] != q && bytes[i] != b'\n' {
                        i += 1;
                    }
                    i = (i + 1).min(bytes.len());
                }
                b'"' => break,
                _ => i += 1,
            }
        }
        let word = &text[start..i];
        let last = word.as_bytes().last().copied();
        if word.len() > 1 && matches!(last, Some(b'.' | b',')) {
            out.push((start, word.len() - 1, OpaqueKind::Other));
            out.push((i - 1, 1, OpaqueKind::Punctuation));
        } else if matches!(word, "." | ",") {
            out.push((start, 1, OpaqueKind::Punctuation));
        } else {
            out.push((start, word.len(), OpaqueKind::Other));
        }
    }
    out
}

/// Whether the node begins an operand that is not part of another one
/// (with `leftmost`, it may also be the first operand of an arithmetic or
/// string expression): abaplint's `findAllExpressions(Source)` finds only
/// the outermost `Source` expressions of a statement.
pub fn starts_outer_source(path: &SyntaxNode, leftmost: bool) -> bool {
    let mut cur = path.clone();
    while let Some(parent) = cur.parent() {
        let kind = parent.kind();
        if kind.is_statement() {
            return true;
        }
        match kind {
            K::ComparisonExpr | K::LogicalExpr | K::NotExpr => return true,
            K::BinaryExpr if !leftmost => return false,
            K::BinaryExpr => {
                let first = parent
                    .children_with_tokens()
                    .find(|e| !e.kind().is_trivia())
                    .and_then(|e| e.into_node());
                if first.as_ref() != Some(&cur) {
                    return false;
                }
            }
            K::NamedArg | K::ParamGroup => {}
            K::ArgList => {
                // the arguments of a method call statement
                return parent
                    .parent()
                    .and_then(|owner| owner.parent())
                    .is_some_and(|s| s.kind() == K::CallStmt);
            }
            _ => return false,
        }
        cur = parent;
    }
    false
}

/// Whether the file belongs to a MIME object (`SMIM`, `W3MI`), whose
/// files the whitespace rules of abaplint skip.
pub fn is_mime_object(cx: &crate::Context<'_>) -> bool {
    cx.file
        .name
        .is_some_and(|n| matches!(n.object_type.as_str(), "SMIM" | "W3MI"))
}

/// Whether the file is ABAP or XML by its name (`.abap`, `.xml`, but not
/// an XSLT source), the files abaplint's `final_newline` and
/// `line_break_style` check.
pub fn is_abap_or_xml_file(cx: &crate::Context<'_>) -> bool {
    let path = cx.file.path;
    cx.file.name.is_some()
        && !is_mime_object(cx)
        && (path.ends_with(".abap") || path.ends_with(".xml"))
        && !path.ends_with(".xslt.source.xml")
}

/// The colons of the chains of a tree, each with the number of parts of
/// its chain: abaplint sees the colon in each part. Native SQL is left out.
pub fn chain_colons(root: &SyntaxNode) -> Vec<(SyntaxToken, usize)> {
    root.descendants()
        .filter(|n| n.kind() == K::ChainStmt && !n.ancestors().any(|a| a.kind() == K::ExecSqlBlock))
        .filter_map(|chain| {
            let colon = chain
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| t.kind() == K::Colon)?;
            let parts = chain.children().filter(|c| c.kind().is_statement()).count();
            Some((colon, parts.max(1)))
        })
        .collect()
}

/// `MODIFY x FROM y` without additions, which abaplint reads as a database
/// statement; kirigami's parser reads it as `MODIFY` of an internal table.
pub fn is_plain_modify_from(node: &SyntaxNode) -> bool {
    if node.kind() != K::ModifyInternalStmt {
        return false;
    }
    let words: Vec<String> = direct_tokens(node)
        .filter(|t| t.kind() == K::Keyword)
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    words == ["MODIFY", "FROM"]
}

/// One element of [`statement_stream`].
#[derive(Debug, Clone)]
pub enum StreamItem {
    Comment(SyntaxToken),
    Statement(SyntaxNode),
}

/// The statements and comments of `root` in abaplint's order: a comment
/// counts as a statement of its own, and a comment inside a statement comes
/// before that statement (abaplint's statement splitter emits it when it
/// meets it, the statement at its period); a comment behind the period comes
/// after it.
pub fn statement_stream(root: &SyntaxNode) -> Vec<StreamItem> {
    fn walk(node: &SyntaxNode, out: &mut Vec<StreamItem>) {
        for child in node.children_with_tokens() {
            match child {
                rowan::NodeOrToken::Token(t) => {
                    if t.kind().is_comment() {
                        out.push(StreamItem::Comment(t));
                    }
                }
                rowan::NodeOrToken::Node(n) if n.kind().is_statement() => {
                    let end = n
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .last()
                        .map_or(0, |t| u32::from(t.text_range().end()));
                    let mut after = Vec::new();
                    for t in n.descendants_with_tokens().filter_map(|e| e.into_token()) {
                        if t.kind().is_comment() {
                            if u32::from(t.text_range().start()) < end {
                                out.push(StreamItem::Comment(t));
                            } else {
                                after.push(StreamItem::Comment(t));
                            }
                        }
                    }
                    out.push(StreamItem::Statement(n));
                    out.extend(after);
                }
                rowan::NodeOrToken::Node(n) => walk(&n, out),
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

/// How abaplint's `Any` structure sees a top-level item of a program, as
/// the selection-event rules (`implicit_start_of_selection`, `empty_event`)
/// read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopLevel {
    /// A selection-screen or list event such as `START-OF-SELECTION`.
    Event(SyntaxNode),
    /// A statement or control structure of abaplint's `Normal` structure;
    /// the node is its first statement.
    Normal(SyntaxNode),
    /// A declaration (`DATA`, `TYPES`, `INCLUDE`, `DEFINE` …): skipped.
    Declaration,
    /// Anything else, such as `REPORT`, `FORM … ENDFORM` or a class.
    Other,
}

/// The top-level items of a file in order, chains split into their parts;
/// comments and empty statements are left out.
pub fn top_level_items(root: &SyntaxNode) -> Vec<TopLevel> {
    let mut out = Vec::new();
    for child in root.children() {
        if child.kind() == K::ChainStmt {
            for part in child.children().filter(|n| n.kind().is_statement()) {
                out.extend(classify_top_level(&part));
            }
        } else {
            out.extend(classify_top_level(&child));
        }
    }
    out
}

fn classify_top_level(node: &SyntaxNode) -> Option<TopLevel> {
    let kind = node.kind();
    if kind == K::EmptyStmt || kind.is_comment() || kind.is_trivia() {
        return None;
    }
    Some(match kind {
        K::StartOfSelectionStmt
        | K::GetNodeStmt
        | K::AtSelectionScreenStmt
        | K::AtLineSelectionStmt
        | K::AtUserCommandStmt
        | K::EndOfSelectionStmt
        | K::InitializationStmt
        | K::TopOfPageStmt
        | K::LoadOfProgramStmt
        | K::EndOfPageStmt => TopLevel::Event(node.clone()),
        K::ClassLocalFriendsStmt
        | K::ClassDeferredStmt
        | K::ReportStmt
        | K::ProgramStmt
        | K::ParametersStmt
        | K::InterfaceDeferredStmt
        | K::SelectionScreenStmt
        | K::SelectOptionsStmt
        | K::ControlsStmt
        | K::TypePoolsStmt
        | K::TypePoolStmt
        | K::FunctionPoolStmt
        | K::FormBlock
        | K::ModuleBlock
        | K::FunctionBlock
        | K::InterfaceBlock
        | K::ClassDefinitionBlock
        | K::ClassImplementationBlock => TopLevel::Other,
        K::CheckStmt
            if Statement::cast(node.clone()).is_some_and(|s| {
                s.tokens()
                    .get(1)
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("SELECT-OPTIONS"))
            }) =>
        {
            TopLevel::Other
        }
        K::TypesStmt
        | K::DataStmt
        | K::ConstantsStmt
        | K::StaticsStmt
        | K::FieldSymbolStmt
        | K::RangesStmt
        | K::TablesStmt
        | K::IncludeStmt
        | K::IncludeTypeStmt
        | K::DefineBlock => TopLevel::Declaration,
        _ if kind.is_statement() => TopLevel::Normal(node.clone()),
        _ => {
            let first = node.descendants().find(|n| n.kind().is_statement())?;
            if classify_top_level(&first) == Some(TopLevel::Declaration) {
                TopLevel::Declaration
            } else {
                TopLevel::Normal(first)
            }
        }
    })
}

/// The last significant token before a node among its siblings.
pub fn prev_significant_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.siblings_with_tokens(rowan::Direction::Prev)
        .skip(1)
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
}

/// A condition of `WHERE` (internal tables, SQL) or inside SQL: abaplint
/// parses those as other expressions.
pub fn is_other_cond(node: &SyntaxNode) -> bool {
    node.ancestors()
        .take_while(|n| !n.kind().is_statement())
        .any(|n| {
            matches!(
                n.kind(),
                K::SqlSelect | K::SqlSource | K::SqlJoin | K::SqlCase | K::SqlField | K::SqlFunc
            ) || (matches!(
                n.kind(),
                K::LogicalExpr | K::ComparisonExpr | K::NotExpr | K::ParenExpr
            )) && prev_significant_token(&n)
                .is_some_and(|t| t.text().eq_ignore_ascii_case("WHERE"))
        })
}

/// The operands a statement writes to, as far as its keywords tell: the
/// left side of an assignment, the operands of `CLEAR`, `FREE` and
/// `REFRESH`, the operand after `INTO`, `TO` (not of `ASSIGN`) and
/// `LINES`, and the actual parameters of `IMPORTING`, `CHANGING`,
/// `RECEIVING` and `TABLES` in calls. An approximation of abaplint's
/// `Target` expressions without a full grammar of all statements.
pub fn write_targets(stmt: &Statement) -> Vec<SyntaxNode> {
    let node = stmt.syntax();
    let mut out = Vec::new();
    match stmt.kind() {
        K::AssignmentStmt => {
            out.extend(node.first_child());
            return out;
        }
        K::ClearStmt | K::FreeStmt | K::RefreshStmt => {
            out.extend(
                node.children()
                    .filter(|n| matches!(n.kind(), K::PathExpr | K::InlineDecl)),
            );
            return out;
        }
        _ => {}
    }
    fn walk(parent: &SyntaxNode, stmt_kind: K, out: &mut Vec<SyntaxNode>) {
        let mut keyword = String::new();
        let mut after = false;
        for e in parent.children_with_tokens() {
            match e {
                rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    let previous = std::mem::replace(&mut keyword, t.text().to_ascii_uppercase());
                    after = match keyword.as_str() {
                        "INTO" | "LINES" => true,
                        // not the bound of `FROM a TO b`, `UP TO`, or
                        // `DEFAULT a TO b`
                        "TO" => {
                            !matches!(
                                stmt_kind,
                                K::AssignStmt
                                    | K::LoopStmt
                                    | K::DeleteInternalStmt
                                    | K::SelectOptionsStmt
                                    | K::ParametersStmt
                            ) && !matches!(previous.as_str(), "FROM" | "UP")
                        }
                        _ => false,
                    };
                }
                rowan::NodeOrToken::Token(t) if !t.kind().is_trivia() => after = false,
                rowan::NodeOrToken::Node(n) => {
                    let writes = matches!(
                        keyword.as_str(),
                        "IMPORTING" | "CHANGING" | "RECEIVING" | "TABLES"
                    );
                    match n.kind() {
                        K::NamedArg if writes => {
                            out.extend(
                                n.children()
                                    .filter(|c| matches!(c.kind(), K::PathExpr | K::InlineDecl))
                                    .last(),
                            );
                        }
                        K::ParamGroup => walk(&n, stmt_kind, out),
                        K::PathExpr | K::InlineDecl if after => out.push(n.clone()),
                        _ => {}
                    }
                    if matches!(n.kind(), K::PathExpr) {
                        for args in n.children().filter(|c| c.kind() == K::ArgList) {
                            walk(&args, stmt_kind, out);
                        }
                    }
                    after = false;
                }
                _ => {}
            }
        }
    }
    walk(node, stmt.kind(), &mut out);
    out
}

/// The period or comma that ends a statement.
pub fn terminator(stmt: &Statement) -> Option<SyntaxToken> {
    let node = stmt.syntax();
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Period)
        .or_else(|| {
            node.siblings_with_tokens(rowan::Direction::Next)
                .skip(1)
                .filter_map(|e| e.into_token())
                .find(|t| matches!(t.kind(), K::Comma | K::Period))
        })
}

/// Deletes a statement, of a chain only its part.
pub fn delete_part(text: &str, stmt: &Statement) -> crate::TextEdit {
    let Some(chain) = stmt.chain() else {
        return crate::util::delete_statement(text, node_span(stmt.syntax()));
    };
    let parts: Vec<Statement> = chain.parts().collect();
    let Some(i) = parts.iter().position(|p| p.syntax() == stmt.syntax()) else {
        return crate::util::delete_statement(text, node_span(stmt.syntax()));
    };
    if parts.len() == 1 {
        return crate::util::delete_statement(text, node_span(chain.syntax()));
    }
    let own = node_span(stmt.syntax());
    if i + 1 == parts.len() {
        // the last part: from the comma before it
        let comma =
            terminator(&parts[i - 1]).map_or(own.start, |t| u32::from(t.text_range().start()));
        crate::TextEdit::delete(Span::new(comma, own.end))
    } else {
        crate::TextEdit::delete(Span::new(own.start, node_span(parts[i + 1].syntax()).start))
    }
}

/// Runs `f` with a typer for the file: the types of its expressions and
/// data objects.
pub fn with_file_typer<R>(
    cx: &crate::Context<'_>,
    file: &kirigami_parser::abap::ast::SourceFile,
    f: impl FnOnce(&kirigami_semantic::exprtype::FileTyper<'_, '_>) -> R,
) -> R {
    use kirigami_parser::abap::ast::AstNode;
    let ft =
        kirigami_semantic::exprtype::FileTyper::new(cx.typer(), cx.file.id, file.syntax().clone());
    f(&ft)
}
