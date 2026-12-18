//! The types of expressions and data objects in one ABAP file: names
//! resolve to the declarations visible at their place, inline declarations
//! take the type of what they are declared from.

use crate::registry::FileId;
use crate::symbols::{Context, Decl, DeclKind, Owner, Place, opener_name};
use crate::types::Type;
use crate::typing::Typer;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;
use rowan::TextRange;
use std::cell::Cell;

/// The name of the void type of what follows a void type, as abaplint
/// names it.
pub const CHECK_SYNTAX_KEY: &str = "CHECK_SYNTAX";

/// Built-in functions that return an integer.
const INTEGER_FUNCTIONS: &[&str] = &[
    "CHARLEN",
    "COUNT",
    "COUNT_ANY_NOT_OF",
    "COUNT_ANY_OF",
    "DBMAXLEN",
    "FIND",
    "FIND_ANY_NOT_OF",
    "FIND_ANY_OF",
    "FIND_END",
    "LINE_INDEX",
    "LINES",
    "NUMOFCHAR",
    "STRLEN",
    "XSTRLEN",
];

/// Built-in functions that return a string.
const STRING_FUNCTIONS: &[&str] = &[
    "BOOLC",
    "CHAR_OFF",
    "CMAX",
    "CMIN",
    "CONCAT_LINES_OF",
    "CONDENSE",
    "ESCAPE",
    "FROM_MIXED",
    "INSERT",
    "MATCH",
    "REPEAT",
    "REPLACE",
    "REVERSE",
    "SEGMENT",
    "SHIFT_LEFT",
    "SHIFT_RIGHT",
    "SUBSTRING",
    "SUBSTRING_AFTER",
    "SUBSTRING_BEFORE",
    "SUBSTRING_FROM",
    "SUBSTRING_TO",
    "TO_LOWER",
    "TO_MIXED",
    "TO_UPPER",
    "TRANSLATE",
];

/// Typing within one file.
pub struct FileTyper<'t, 'r> {
    pub typer: &'t Typer<'r>,
    pub file: FileId,
    pub root: SyntaxNode,
    depth: Cell<usize>,
}

fn upper(t: &SyntaxToken) -> String {
    t.text().to_ascii_uppercase()
}

fn significant(e: &NodeOrToken<SyntaxNode, SyntaxToken>) -> bool {
    match e {
        NodeOrToken::Node(_) => true,
        NodeOrToken::Token(t) => !t.kind().is_trivia(),
    }
}

/// The context and procedure a node is in.
pub fn place_of(node: &SyntaxNode) -> Place {
    let mut procedure = None;
    let mut context = Context::Program;
    for a in node.ancestors() {
        match a.kind() {
            K::MethodBlock if procedure.is_none() => procedure = opener_name(&a),
            K::FormBlock if procedure.is_none() => {
                procedure = opener_name(&a).map(|n| format!("FORM {n}"))
            }
            K::FunctionBlock if procedure.is_none() => {
                procedure = opener_name(&a).map(|n| format!("FUNCTION {n}"))
            }
            K::ClassDefinitionBlock | K::ClassImplementationBlock => {
                context = Context::Class(opener_name(&a).unwrap_or_default());
                break;
            }
            K::InterfaceBlock => {
                context = Context::Interface(opener_name(&a).unwrap_or_default());
                break;
            }
            _ => {}
        }
    }
    Place { context, procedure }
}

/// The statement a node is in.
pub fn statement_of(node: &SyntaxNode) -> Option<SyntaxNode> {
    node.ancestors().find(|a| a.kind().is_statement())
}

impl<'t, 'r> FileTyper<'t, 'r> {
    pub fn new(typer: &'t Typer<'r>, file: FileId, root: SyntaxNode) -> FileTyper<'t, 'r> {
        FileTyper {
            typer,
            file,
            root,
            depth: Cell::new(0),
        }
    }

    fn guarded(&self, f: impl FnOnce() -> Type) -> Type {
        if self.depth.get() > 48 {
            return Type::unknown("too deep");
        }
        self.depth.set(self.depth.get() + 1);
        let out = f();
        self.depth.set(self.depth.get() - 1);
        out
    }

    /// The declaration of a data object visible at the node: of its
    /// procedure in this file, else as the typer resolves it.
    pub fn local_decl(&self, name: &str, place: &Place) -> Option<&'r Decl> {
        let info = self.typer.registry.info(self.file);
        info.symbols.decls.iter().find(|d| {
            d.name == name
                && d.kind != DeclKind::Type
                && d.place == *place
                && place.procedure.is_some()
                && d.owner == Owner::Local
        })
    }

    /// Whether a data object of this name is declared at a node: local,
    /// inline, an attribute or global data of the program.
    pub fn is_data_object(&self, name: &str, at: &SyntaxNode) -> bool {
        let name = name.to_ascii_uppercase();
        let place = place_of(at);
        if self.local_decl(&name, &place).is_some() {
            return true;
        }
        let info = self.typer.registry.info(self.file);
        if info
            .symbols
            .decls
            .iter()
            .any(|d| d.name == name && d.kind == DeclKind::Inline && d.place == place)
        {
            return true;
        }
        self.typer.variable_type(&name, &place).is_some()
    }

    /// The type of a data object by name at a node.
    pub fn variable(&self, name: &str, at: &SyntaxNode) -> Type {
        let name = name.to_ascii_uppercase();
        let place = place_of(at);
        if let Some(d) = self.local_decl(&name, &place) {
            return self.decl_type(d);
        }
        if name == "SUPER"
            && let Context::Class(c) = &place.context
        {
            return match self.typer.class(c).and_then(|c| c.superclass) {
                Some(s) => Type::object_ref(&s),
                None => Type::void("SUPER"),
            };
        }
        // inline declarations outside of procedures
        if place.procedure.is_none() {
            let info = self.typer.registry.info(self.file);
            if let Some(d) = info
                .symbols
                .decls
                .iter()
                .find(|d| d.name == name && d.kind == DeclKind::Inline && d.place == place)
            {
                return self.decl_type(d);
            }
        }
        match self.typer.variable_type(&name, &place) {
            Some(t) => t,
            None => match self.typer.class(&name) {
                Some(_) => Type::unknown(format!("{name} is a class")),
                None => Type::void(&name),
            },
        }
    }

    /// The type of a declaration; inline declarations of this file are
    /// inferred from their statement.
    pub fn decl_type(&self, d: &Decl) -> Type {
        if d.typing.is_some() {
            return self.typer.decl_type(d);
        }
        let range = TextRange::new(d.span.start.into(), d.span.end.into());
        if range.end() > self.root.text_range().end() {
            return Type::void("inline");
        }
        let tok = match self.root.covering_element(range) {
            NodeOrToken::Token(t) => t,
            NodeOrToken::Node(n) => match n.first_token() {
                Some(t) => t,
                None => return Type::void("inline"),
            },
        };
        if span_of(tok.text_range()) != d.span {
            return Type::void("inline");
        }
        self.guarded(|| self.inline_type(&tok))
    }

    /// The type an inline declaration (`DATA(x)`, `FIELD-SYMBOL(<f>)`)
    /// takes from its statement.
    fn inline_type(&self, name: &SyntaxToken) -> Type {
        let Some(decl) = name.parent().filter(|p| p.kind() == K::InlineDecl) else {
            return Type::void("inline");
        };
        let Some(stmt) = statement_of(&decl) else {
            return Type::void("inline");
        };
        let keywords_before = |n: &SyntaxNode| -> Vec<String> {
            let mut out = Vec::new();
            let mut e = n.prev_sibling_or_token();
            while let Some(x) = e {
                match &x {
                    NodeOrToken::Token(t) if t.kind() == K::Keyword => out.push(upper(t)),
                    NodeOrToken::Token(t) if t.kind().is_trivia() => {}
                    _ => break,
                }
                e = x.prev_sibling_or_token();
            }
            out
        };
        // the inline declaration may sit in a nested node (NamedArg)
        let direct = decl.parent().is_some_and(|p| p == stmt);
        match stmt.kind() {
            K::AssignmentStmt | K::MoveStmt if direct => {
                let source = stmt.children().filter(|c| c.kind() != K::InlineDecl).last();
                match source {
                    Some(s) => self.type_of(&s),
                    None => Type::void("inline"),
                }
            }
            K::LoopStmt | K::ReadTableStmt | K::InsertInternalStmt | K::AppendStmt if direct => {
                let kws = keywords_before(&decl);
                let table = if matches!(stmt.kind(), K::LoopStmt | K::ReadTableStmt) {
                    stmt.children()
                        .find(|c| c.kind() == K::PathExpr || c.kind() == K::ConstructorExpr)
                } else {
                    // the target table follows `INTO`, `INTO TABLE` or `TO`
                    stmt.children().find(|c| {
                        c.kind() == K::PathExpr
                            && keywords_before(c)
                                .first()
                                .is_some_and(|k| matches!(k.as_str(), "INTO" | "TABLE" | "TO"))
                    })
                };
                let row = match table {
                    Some(t) => match self.type_of(&t) {
                        Type::Table(t) => t.row.clone(),
                        other @ (Type::Void(_) | Type::Unknown(_)) => other,
                        _ => Type::void("row"),
                    },
                    None => Type::void("row"),
                };
                if kws.first().is_some_and(|k| k == "INTO")
                    && kws.get(1).is_some_and(|k| k == "REFERENCE")
                {
                    Type::data_ref(row)
                } else {
                    row
                }
            }
            // `ASSIGN src TO FIELD-SYMBOL(<fs>)`: the type of the source
            K::AssignStmt if direct => {
                let words: Vec<String> = stmt
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| t.kind() == K::Keyword)
                    .map(|t| upper(&t))
                    .collect();
                let source = stmt.children().next().filter(|c| c.kind() == K::PathExpr);
                match source {
                    Some(src)
                        if words.first().is_some_and(|w| w == "ASSIGN")
                            && words.get(1).is_some_and(|w| w == "TO")
                            && words.len() == 2 =>
                    {
                        self.type_of(&src)
                    }
                    _ => Type::void("assign"),
                }
            }
            K::CatchStmt if direct => {
                let class = stmt
                    .children()
                    .filter(|c| c.kind() == K::TypeName)
                    .last()
                    .map(|t| t.text().to_string().trim().to_ascii_uppercase());
                match class {
                    Some(c) if self.typer.class(&c).is_some() => Type::object_ref(&c),
                    Some(c) => Type::void(&c),
                    None => Type::void("catch"),
                }
            }
            _ => Type::void("inline"),
        }
    }

    /// The type of an expression node.
    pub fn type_of(&self, node: &SyntaxNode) -> Type {
        self.guarded(|| self.type_of_inner(node))
    }

    fn type_of_inner(&self, node: &SyntaxNode) -> Type {
        match node.kind() {
            K::Literal => {
                let Some(t) = node
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .find(|t| !t.kind().is_trivia())
                else {
                    return Type::void("literal");
                };
                match t.kind() {
                    K::CharLiteral => {
                        let len = t.text().chars().count().saturating_sub(2).max(1) as u32;
                        Type::Char(len)
                    }
                    K::StringLiteral => Type::String,
                    K::Number => Type::Integer { bytes: 4 },
                    _ => Type::void("literal"),
                }
            }
            K::TemplateExpr => Type::String,
            K::ParenExpr => match node.children().next() {
                Some(c) => self.type_of(&c),
                None => Type::void("paren"),
            },
            K::BinaryExpr => {
                let is_concat = node
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| t.kind() == K::Operator && t.text() == "&&");
                if is_concat {
                    Type::String
                } else {
                    match node.children().next() {
                        Some(c) => self.type_of(&c),
                        None => Type::void("binary"),
                    }
                }
            }
            K::PathExpr => self.path_type(node),
            K::ConstructorExpr => self.constructor_type(node),
            _ => Type::void("expression"),
        }
    }

    fn type_name_at(&self, name: &SyntaxNode) -> Option<String> {
        let text: String = name
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
            .map(|t| t.text().to_string())
            .collect();
        if text.is_empty() || text == "#" {
            None
        } else {
            Some(text.to_ascii_uppercase())
        }
    }

    fn constructor_type(&self, node: &SyntaxNode) -> Type {
        let Some(op) = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == K::Keyword)
            .map(|t| upper(&t))
        else {
            return Type::void("constructor");
        };
        let ty = node
            .children()
            .find(|c| c.kind() == K::TypeName)
            .and_then(|t| self.type_name_at(&t));
        let place = place_of(node);
        let first_arg = || node.children().find(|c| c.kind() != K::TypeName);
        match (op.as_str(), ty) {
            ("NEW", Some(t)) => {
                if self.typer.class(&t).is_some() {
                    Type::object_ref(&t)
                } else {
                    match self.typer.type_name(&t, &place) {
                        Type::Void(v) => Type::Void(v),
                        Type::Unknown(u) => Type::Unknown(u),
                        x => Type::data_ref(x),
                    }
                }
            }
            ("CAST", Some(t)) => {
                if self.typer.class(&t).is_some() {
                    Type::object_ref(&t)
                } else {
                    match self.typer.type_name(&t, &place) {
                        Type::Void(v) => Type::Void(v),
                        x => x,
                    }
                }
            }
            ("REF", Some(t)) => Type::data_ref(self.typer.type_name(&t, &place)),
            ("REF", None) => match first_arg() {
                Some(a) => Type::data_ref(self.type_of(&a)),
                None => Type::void("ref"),
            },
            ("FILTER", None) => match first_arg() {
                Some(a) => self.type_of(&a),
                None => Type::void("filter"),
            },
            (_, Some(t)) => self.typer.type_name(&t, &place),
            _ => Type::void("#"),
        }
    }

    /// The type of a method's result: `class` and the method name.
    fn call_result(&self, class: &str, method: &str) -> Type {
        match self.typer.returning(class, method) {
            Some(t) => t,
            // a method of a class outside the project: void, named after the class as abaplint does
            None if self.typer.class(class).is_none() => Type::void(class),
            // inherited from a superclass outside the project: void, named after it
            None => match self
                .typer
                .lineage(class)
                .last()
                .and_then(|c| c.superclass.clone())
            {
                Some(s) if self.typer.class(&s).is_none() => Type::void(&s),
                _ => Type::void(method),
            },
        }
    }

    fn path_type(&self, node: &SyntaxNode) -> Type {
        self.path_prefix_type(node, usize::MAX)
    }

    /// The type of the first `count` significant children of a path
    /// (`a->b( )->c`: 3 for `a->b`).
    pub fn path_prefix_type(&self, node: &SyntaxNode, count: usize) -> Type {
        let mut elements: Vec<_> = node.children_with_tokens().filter(significant).collect();
        elements.truncate(count);
        let place = place_of(node);
        let mut i;
        let mut ty: Type;
        let ident = |e: &NodeOrToken<SyntaxNode, SyntaxToken>| match e {
            NodeOrToken::Token(t) if t.kind() == K::Ident => Some(t.clone()),
            _ => None,
        };
        let is_args = |e: Option<&NodeOrToken<SyntaxNode, SyntaxToken>>| matches!(e, Some(NodeOrToken::Node(n)) if n.kind() == K::ArgList);
        let sel = |e: Option<&NodeOrToken<SyntaxNode, SyntaxToken>>| match e {
            Some(NodeOrToken::Token(t)) if t.kind() == K::Selector => Some(t.text().to_string()),
            _ => None,
        };
        match elements.first() {
            Some(NodeOrToken::Node(n)) => {
                ty = self.type_of(n);
                i = 1;
            }
            Some(e) => {
                let Some(t) = ident(e) else {
                    return Type::void("path");
                };
                let mut name = upper(&t);
                let mut first = 1;
                // `intf~meth( )` of the own class
                if sel(elements.get(1)).as_deref() == Some("~")
                    && let Some(m) = elements.get(2).and_then(ident)
                {
                    name = format!("{name}~{}", upper(&m));
                    first = 3;
                }
                if first == 3 && !is_args(elements.get(3)) {
                    // `intf~attr` of the own class
                    let (intf, attr) = name.split_once('~').unwrap_or_default();
                    ty = match self.typer.member(intf, attr, false) {
                        Some((_, d)) => self.typer.decl_type(d),
                        None => return Type::void(&name),
                    };
                    i = 3;
                } else if is_args(elements.get(first)) {
                    // a function or method of the own class
                    i = first + 1;
                    ty = if INTEGER_FUNCTIONS.contains(&name.as_str()) {
                        Type::Integer { bytes: 4 }
                    } else if STRING_FUNCTIONS.contains(&name.as_str()) {
                        Type::String
                    } else if name == "XSDBOOL" {
                        Type::Char(1)
                    } else {
                        match &place.context {
                            Context::Class(c) => self.call_result(c, &name),
                            _ => Type::void(&name),
                        }
                    };
                } else if sel(elements.get(1)).as_deref() == Some("=>") {
                    // static access: class=>member
                    let Some(member) = elements.get(2).and_then(ident) else {
                        return Type::void(&name);
                    };
                    let m = upper(&member);
                    if self.typer.class(&name).is_none() {
                        return self.void_or_unknown(&name);
                    }
                    if is_args(elements.get(3)) {
                        ty = self.call_result(&name, &m);
                        i = 4;
                    } else {
                        ty = match self.typer.member(&name, &m, false) {
                            Some((_, d)) => self.typer.decl_type(d),
                            None => Type::void(&m),
                        };
                        i = 3;
                    }
                } else {
                    ty = self.variable(&name, node);
                    i = 1;
                }
            }
            None => return Type::void("path"),
        }
        while i < elements.len() {
            match ty {
                // abaplint: a method call on a void object keeps its name
                Type::Void(v)
                    if sel(elements.get(i)).as_deref() == Some("->")
                        && is_args(elements.get(i + 2)) =>
                {
                    return Type::Void(v);
                }
                // abaplint: whatever else follows a void is void, without name
                Type::Void(_) => return Type::void(CHECK_SYNTAX_KEY),
                Type::Unknown(_) => return ty,
                _ => {}
            }
            match &elements[i] {
                NodeOrToken::Token(t) if t.kind() == K::Dash => {
                    let Some(c) = elements.get(i + 1).and_then(ident) else {
                        return Type::void("component");
                    };
                    let row_or_self = match &ty {
                        Type::Table(t) if t.header_line => t.row.clone(),
                        other => other.clone(),
                    };
                    ty = match row_or_self.component(&upper(&c)) {
                        Some(x) => x.clone(),
                        None => return Type::void("component"),
                    };
                    i += 2;
                }
                NodeOrToken::Token(t) if t.kind() == K::Selector && t.text() == "->*" => {
                    ty = match &ty {
                        Type::DataRef(inner) => (**inner).clone(),
                        _ => return Type::void("deref"),
                    };
                    i += 1;
                }
                NodeOrToken::Token(t)
                    if t.kind() == K::Selector
                        && t.text() == "->"
                        && elements
                            .get(i + 1)
                            .and_then(|e| e.as_token())
                            .is_some_and(|s| s.text() == "*") =>
                {
                    // `ref->*`
                    ty = match &ty {
                        Type::DataRef(inner) => (**inner).clone(),
                        _ => return Type::void("deref"),
                    };
                    i += 2;
                }
                NodeOrToken::Token(t) if t.kind() == K::Selector && t.text() == "->" => {
                    let Some(m) = elements.get(i + 1).and_then(ident) else {
                        return Type::void("member");
                    };
                    let mut m = upper(&m);
                    // `ref->intf~member`
                    let mut skip = 0;
                    if sel(elements.get(i + 2)).as_deref() == Some("~")
                        && let Some(n) = elements.get(i + 3).and_then(ident)
                    {
                        m = format!("{m}~{}", upper(&n));
                        skip = 2;
                    }
                    i += skip;
                    match &ty {
                        Type::ObjectRef(c) => {
                            let c = c.to_string();
                            if is_args(elements.get(i + 2)) {
                                ty = self.call_result(&c, &m);
                                i += 3;
                            } else {
                                ty = match self.typer.member(&c, &m, false) {
                                    Some((_, d)) => self.typer.decl_type(d),
                                    None => Type::void(&m),
                                };
                                i += 2;
                            }
                        }
                        Type::DataRef(inner) => {
                            // `ref->comp`
                            ty = match inner.component(&m) {
                                Some(x) => x.clone(),
                                None => return Type::void(&m),
                            };
                            i += 2;
                        }
                        // a member of a void object is void, as abaplint keeps the name
                        Type::Void(v) => return Type::Void(v.clone()),
                        _ => return Type::void(&m),
                    }
                }
                NodeOrToken::Node(n) if n.kind() == K::TableExpr => {
                    ty = match &ty {
                        Type::Table(t) => t.row.clone(),
                        _ => return Type::void("table expression"),
                    };
                    i += 1;
                }
                _ => return Type::void("path"),
            }
        }
        ty
    }

    fn void_or_unknown(&self, name: &str) -> Type {
        if self.typer.ddic.in_error_namespace(name) {
            Type::unknown(format!("{name} not found"))
        } else {
            Type::void(name)
        }
    }
}
