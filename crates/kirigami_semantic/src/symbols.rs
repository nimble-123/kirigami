//! The symbols of an ABAP file: what it declares and which names it
//! mentions where.
//!
//! The analysis is by name, not by type: a name in a procedure resolves to
//! a declaration of the procedure (also of an enclosing `FOR` or `LET`)
//! when there is one; otherwise it stays *free* and is resolved across
//! files and objects by the rules (attributes, method parameters, global
//! data of a program). Names after `->`, `=>` and `~` are collected as
//! components, without the type they belong to.

use abap_syntax::Span;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The code a name is mentioned in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Context {
    /// A program, function group or type pool outside of classes and
    /// interfaces, forms and function modules included.
    Program,
    /// The definition or implementation of a class, in upper case.
    Class(String),
    /// The definition of an interface, in upper case.
    Interface(String),
}

/// A context and the procedure in it: `METHOD m` in upper case
/// (`ZIF_A~M`), `FORM f` as `FORM F`, a function module as `FUNCTION F`;
/// `None` outside of procedures.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub context: Context,
    pub procedure: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeclKind {
    /// `DATA`, `CLASS-DATA`
    Data,
    Constant,
    Static,
    FieldSymbol,
    /// `DATA( )`, `FINAL( )`, `FIELD-SYMBOL( )`
    Inline,
    /// A parameter of a method or form.
    Parameter,
    /// `TABLES`
    Tables,
    /// `PARAMETERS`, `SELECT-OPTIONS`
    Selection,
    /// `RANGES`
    Range,
    /// A variable of `FOR`, `LET` or `INIT` in a constructor expression.
    Expression,
    /// `TYPES`
    Type,
}

/// Who a declaration belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    /// A procedure or constructor expression: [`Decl::used`] is final.
    Local,
    /// The global data of a program or function group.
    Global,
    /// An attribute or type of a class or interface (`method` is `None`),
    /// or a parameter of one of its methods.
    Member {
        /// In upper case.
        class: String,
        /// In upper case.
        method: Option<String>,
        interface: bool,
    },
}

/// A declared name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Decl {
    /// In upper case.
    pub name: String,
    pub span: Span,
    pub kind: DeclKind,
    pub owner: Owner,
    /// A local declaration is mentioned in its procedure.
    pub used: bool,
    /// A parameter of an event handler or of a RAP handler method.
    pub handler_parameter: bool,
    /// A parameter of an abstract method.
    pub abstract_parameter: bool,
    /// The `RETURNING` parameter of a method: `RETURN value` writes it.
    pub returning: bool,
    /// Where a local declaration is mentioned, in source order: the
    /// identifiers that resolve to it (not its own name).
    pub refs: Vec<Span>,
    /// The typing as written, `None` for inline declarations and the
    /// variables of constructor expressions.
    pub typing: Option<crate::typeref::TypeRef>,
    /// Where the declaration is.
    pub place: Place,
}

/// The prefix of type names in [`Symbols::free`] and
/// [`Symbols::components`]: types and data have their own names.
pub const TYPE_PREFIX: &str = "%T ";

impl Decl {
    /// The name as [`Symbols::free`] and [`Symbols::components`] write it:
    /// types with [`TYPE_PREFIX`].
    pub fn key(&self) -> String {
        if self.kind == DeclKind::Type {
            format!("{TYPE_PREFIX}{}", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// The name `RETURN value` mentions: the `RETURNING` parameter.
pub const RETURNING: &str = "%RETURNING";

/// What an ABAP file declares and mentions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Symbols {
    pub decls: Vec<Decl>,
    /// The names mentioned per place that no local declaration resolves.
    pub free: BTreeMap<Place, BTreeSet<String>>,
    /// The names after `->`, `=>` and `~`, with the class or interface
    /// before `=>` or `~` if it is written as a plain name (`zcl_a=>c`),
    /// else empty (`lo->a`).
    pub components: BTreeSet<(String, String)>,
    /// The words of macro bodies: they may mention any name.
    pub macro_words: BTreeSet<String>,
    /// The function modules the file implements, in upper case, with the
    /// span of the name after `FUNCTION`.
    pub functions: Vec<(String, Span)>,
}

impl Symbols {
    /// The symbols of an ABAP source.
    pub fn of(file: &SourceFile) -> Symbols {
        let mut w = Walker {
            syms: Symbols::default(),
            place: Place {
                context: Context::Program,
                procedure: None,
            },
            scopes: Vec::new(),
            depth: [0; 2],
            in_enum: false,
            pending: HashSet::new(),
            structures: [Vec::new(), Vec::new()],
            enum_name: None,
        };
        w.walk(file.syntax());
        w.flush();
        w.syms
    }

    /// The names that may mention members of classes and interfaces or
    /// the types of type pools: the free names and those after `->`, `=>`,
    /// `~`.
    pub fn member_names(&self) -> BTreeSet<&str> {
        let mut out: BTreeSet<&str> = self.components.iter().map(|(_, n)| n.as_str()).collect();
        for names in self.free.values() {
            out.extend(names.iter().map(String::as_str));
        }
        out
    }

    /// Whether `name` (upper case) is mentioned free at `place`.
    pub fn mentions(&self, place: &Place, name: &str) -> bool {
        self.free.get(place).is_some_and(|s| s.contains(name))
    }
}

struct Walker {
    syms: Symbols,
    place: Place,
    /// The local scopes, innermost last: name to declaration index.
    scopes: Vec<HashMap<String, usize>>,
    /// The `BEGIN OF` depth of data (0) and types (1) declarations.
    depth: [u32; 2],
    /// Inside `TYPES BEGIN OF ENUM`: the values are constants.
    in_enum: bool,
    /// The free names of the current place, not yet in `free`.
    pending: HashSet<String>,
    /// The open `BEGIN OF` structures of data (0) and types (1): the
    /// declaration of the outermost one, the name and the parts.
    structures: [Vec<OpenStructure>; 2],
    /// The enumerated type whose values follow.
    enum_name: Option<String>,
}

/// An open `BEGIN OF`: the declaration of the outermost structure, the
/// name and the parts.
type OpenStructure = (Option<usize>, String, Vec<crate::typeref::StructPart>);

/// A name in upper case, without the escape `!`.
fn upper(t: &SyntaxToken) -> String {
    t.text().trim_start_matches('!').to_ascii_uppercase()
}

fn first_ident(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|t| t.kind() == K::Ident)
}

fn name_of(node: &SyntaxNode) -> Option<String> {
    let name = node.children().find(|n| n.kind() == K::Name)?;
    Some(
        name.descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| matches!(t.kind(), K::Ident | K::Selector))
            .map(|t| upper(&t))
            .collect(),
    )
}

/// The name a block opens with (`CLASS x`, `METHOD y`), in upper case.
pub fn opener_name(block: &SyntaxNode) -> Option<String> {
    let opener = block.children().find(|n| n.kind().is_statement())?;
    name_of(&opener).or_else(|| first_ident(&opener).map(|t| upper(&t)))
}

fn is_keyword(t: &SyntaxToken, word: &str) -> bool {
    t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word)
}

fn significant(t: &SyntaxToken) -> bool {
    !t.kind().is_trivia() && t.kind() != K::Pragma
}

fn prev_sibling_token(t: &SyntaxToken) -> Option<SyntaxToken> {
    let mut e = t.prev_sibling_or_token();
    while let Some(x) = e {
        match x {
            NodeOrToken::Token(tok) if !significant(&tok) => e = tok.prev_sibling_or_token(),
            NodeOrToken::Token(tok) => return Some(tok),
            NodeOrToken::Node(_) => return None,
        }
    }
    None
}

/// The name-like parts of an opaque word (`lv_a+2(lv_len)`, macro bodies).
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '<' | '>' | '%')))
        .filter(|w| w.chars().next().is_some_and(|c| !c.is_ascii_digit()))
        .map(str::to_ascii_uppercase)
}

const DATA_DECLS: &[K] = &[
    K::DataStmt,
    K::ClassDataStmt,
    K::ConstantsStmt,
    K::StaticsStmt,
];

impl Walker {
    fn walk(&mut self, node: &SyntaxNode) {
        match node.kind() {
            K::ClassDefinitionBlock | K::ClassImplementationBlock => {
                let name = opener_name(node).unwrap_or_default();
                self.within(Context::Class(name), None, node);
            }
            K::InterfaceBlock => {
                let name = opener_name(node).unwrap_or_default();
                self.within(Context::Interface(name), None, node);
            }
            K::MethodBlock => {
                let name = opener_name(node).unwrap_or_default();
                let context = self.place.context.clone();
                self.procedure(context, name, node);
            }
            K::FormBlock => {
                let name = opener_name(node).unwrap_or_default();
                self.procedure(Context::Program, format!("FORM {name}"), node);
            }
            K::FunctionBlock => {
                if let Some(t) = node
                    .children()
                    .find(|n| n.kind() == K::FunctionStmt)
                    .as_ref()
                    .and_then(first_ident)
                {
                    self.syms
                        .functions
                        .push((upper(&t), span_of(t.text_range())));
                }
                let name = opener_name(node).unwrap_or_default();
                self.procedure(Context::Program, format!("FUNCTION {name}"), node);
            }
            K::DefineBlock => {
                for t in node
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| t.kind() == K::Opaque)
                {
                    self.syms.macro_words.extend(words(t.text()));
                }
            }
            k if k.is_statement() => self.statement(node),
            _ => {
                for c in node.children() {
                    self.walk(&c);
                }
            }
        }
    }

    fn within(&mut self, context: Context, procedure: Option<String>, node: &SyntaxNode) {
        self.flush();
        let saved = std::mem::replace(&mut self.place, Place { context, procedure });
        for c in node.children() {
            self.walk(&c);
        }
        self.flush();
        self.place = saved;
    }

    /// Moves the names mentioned at the current place into `free`.
    fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let names = std::mem::take(&mut self.pending);
        self.syms
            .free
            .entry(self.place.clone())
            .or_default()
            .extend(names);
    }

    fn procedure(&mut self, context: Context, name: String, node: &SyntaxNode) {
        let saved_scopes = std::mem::take(&mut self.scopes);
        self.scopes.push(HashMap::new());
        self.within(context, Some(name), node);
        self.scopes = saved_scopes;
    }

    fn owner(&self) -> Owner {
        if !self.scopes.is_empty() {
            return Owner::Local;
        }
        match &self.place.context {
            Context::Program => Owner::Global,
            Context::Class(c) => Owner::Member {
                class: c.clone(),
                method: None,
                interface: false,
            },
            Context::Interface(i) => Owner::Member {
                class: i.clone(),
                method: None,
                interface: true,
            },
        }
    }

    fn declare(&mut self, t: &SyntaxToken, kind: DeclKind, owner: Owner) -> usize {
        let name = upper(t);
        let index = self.syms.decls.len();
        let local = owner == Owner::Local;
        self.syms.decls.push(Decl {
            name: name.clone(),
            span: span_of(t.text_range()),
            kind,
            owner,
            used: false,
            handler_parameter: false,
            abstract_parameter: false,
            returning: false,
            refs: Vec::new(),
            typing: None,
            place: self.place.clone(),
        });
        if local && let Some(scope) = self.scopes.last_mut() {
            scope.insert(self.syms.decls[index].key(), index);
        }
        index
    }

    fn mention(&mut self, name: String) {
        self.mention_at(name, None);
    }

    /// A mention by an identifier: a local declaration it resolves to
    /// records where.
    fn mention_at(&mut self, name: String, at: Option<&SyntaxToken>) {
        for scope in self.scopes.iter().rev() {
            if let Some(&i) = scope.get(&name) {
                let d = &mut self.syms.decls[i];
                d.used = true;
                if let Some(t) = at {
                    d.refs.push(span_of(t.text_range()));
                }
                return;
            }
        }
        self.pending.insert(name);
    }

    /// One statement: its declarations, then its mentions.
    fn statement(&mut self, node: &SyntaxNode) {
        let mut skip: Vec<SyntaxToken> = Vec::new();
        let kind = node.kind();
        let owner = self.owner();
        if kind == K::IncludeTypeStmt {
            // `INCLUDE TYPE|STRUCTURE x [AS name] [RENAMING WITH SUFFIX s]`
            // between `BEGIN OF` and `END OF`
            let group = if self.structures[1].is_empty() { 0 } else { 1 };
            let words: Vec<String> = node
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .filter(significant)
                .map(|t| upper(&t))
                .collect();
            let after = |w: &str| {
                words
                    .iter()
                    .position(|x| x == w)
                    .and_then(|i| words.get(i + 1))
                    .cloned()
            };
            if let Some(name) = node.children().find(|n| n.kind() == K::TypeName)
                && let Some(top) = self.structures[group].last_mut()
            {
                let name: String = name
                    .descendants_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(significant)
                    .map(|t| upper(&t))
                    .collect();
                let typing = if words.get(1).is_some_and(|w| w == "STRUCTURE") {
                    crate::typeref::TypeRef::Like(name)
                } else {
                    crate::typeref::TypeRef::Type {
                        name,
                        length: None,
                        decimals: None,
                    }
                };
                top.2.push(crate::typeref::StructPart::Include {
                    typing,
                    suffix: after("SUFFIX").unwrap_or_default(),
                    group: after("AS"),
                });
            }
        }
        // `INCLUDE STRUCTURE s` names a data object
        if kind == K::IncludeTypeStmt
            && node
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .any(|t| is_keyword(&t, "STRUCTURE"))
            && let Some(name) = node.children().find(|n| n.kind() == K::TypeName)
        {
            let name: String = name
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .filter(significant)
                .map(|t| upper(&t))
                .collect();
            self.mention(name);
        }
        // `SELECT … FROM t` without `INTO` reads into the work area `TABLES t`
        if matches!(kind, K::SelectStmt)
            && !node.descendants().any(|n| n.kind() == K::SqlInto)
        {
            for source in node.descendants().filter(|n| n.kind() == K::SqlSource) {
                if let Some(name) = source.children().find(|n| n.kind() == K::TypeName) {
                    self.mention(name.text().to_string().trim().to_ascii_uppercase());
                }
            }
        }
        if DATA_DECLS.contains(&kind) || kind == K::TypesStmt {
            let group = usize::from(kind == K::TypesStmt);
            let decl_kind = match kind {
                K::TypesStmt => DeclKind::Type,
                K::ConstantsStmt => DeclKind::Constant,
                K::StaticsStmt => DeclKind::Static,
                _ => DeclKind::Data,
            };
            for d in node.children().filter_map(Declaration::cast) {
                let Some(name) = d.name() else { continue };
                skip.push(name.clone());
                let idents: Vec<SyntaxToken> = d
                    .syntax()
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| t.kind() == K::Ident)
                    .collect();
                // `BEGIN OF ENUM e STRUCTURE s`: `s` is a constant
                let structure = idents
                    .get(1)
                    .filter(|t| prev_sibling_token(t).is_some_and(|p| is_keyword(&p, "STRUCTURE")));
                if d.is_end() || structure.is_some() {
                    skip.extend(idents.iter().cloned());
                }
                let is_enum = d
                    .syntax()
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| is_keyword(&t, "ENUM"));
                let typing = crate::typeref::of_declaration(d.syntax());
                if d.is_end() {
                    self.depth[group] = self.depth[group].saturating_sub(1);
                    if is_enum {
                        self.in_enum = false;
                        self.enum_name = None;
                    } else if let Some((index, sname, parts)) = self.structures[group].pop() {
                        let st = crate::typeref::TypeRef::Structure(parts);
                        match self.structures[group].last_mut() {
                            Some(parent) => parent
                                .2
                                .push(crate::typeref::StructPart::Component(sname, st)),
                            None => {
                                if let Some(i) = index {
                                    self.syms.decls[i].typing = Some(st);
                                }
                            }
                        }
                    }
                } else if d.is_begin() {
                    let mut index = None;
                    if self.depth[group] == 0 {
                        index = Some(self.declare(&name, decl_kind, owner.clone()));
                    }
                    self.depth[group] += 1;
                    if is_enum && group == 1 {
                        let enum_type = crate::typeref::TypeRef::Enum(upper(&name));
                        if let Some(i) = index {
                            self.syms.decls[i].typing = Some(enum_type.clone());
                        }
                        self.enum_name = Some(upper(&name));
                        match structure {
                            Some(s) => {
                                self.declare(s, DeclKind::Constant, owner.clone());
                            }
                            None => self.in_enum = true,
                        }
                    } else {
                        self.structures[group].push((index, upper(&name), Vec::new()));
                    }
                } else if self.depth[group] == 0 {
                    let i = self.declare(&name, decl_kind, owner.clone());
                    self.syms.decls[i].typing = Some(typing);
                } else if self.in_enum && group == 1 && self.depth[group] == 1 {
                    let i = self.declare(&name, DeclKind::Constant, owner.clone());
                    self.syms.decls[i].typing =
                        self.enum_name.clone().map(crate::typeref::TypeRef::Enum);
                } else if let Some(top) = self.structures[group].last_mut() {
                    let component = upper(&name);
                    if component == "INCLUDE"
                        && !matches!(typing, crate::typeref::TypeRef::Default { .. })
                    {
                        let words: Vec<String> = d
                            .syntax()
                            .descendants_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .filter(significant)
                            .map(|t| upper(&t))
                            .collect();
                        let after = |w: &str| {
                            words
                                .iter()
                                .position(|x| x == w)
                                .and_then(|i| words.get(i + 1))
                                .cloned()
                        };
                        top.2.push(crate::typeref::StructPart::Include {
                            typing,
                            suffix: after("SUFFIX").unwrap_or_default(),
                            group: after("AS"),
                        });
                    } else {
                        top.2
                            .push(crate::typeref::StructPart::Component(component, typing));
                    }
                }
            }
        } else {
            match kind {
                K::FieldSymbolStmt
                | K::TablesStmt
                | K::ParametersStmt
                | K::SelectOptionsStmt
                | K::RangesStmt => {
                    if let Some(t) = first_ident(node) {
                        let k = match kind {
                            K::FieldSymbolStmt => DeclKind::FieldSymbol,
                            K::TablesStmt => DeclKind::Tables,
                            K::RangesStmt => DeclKind::Range,
                            _ => DeclKind::Selection,
                        };
                        skip.push(t.clone());
                        let i = self.declare(&t, k, owner.clone());
                        self.syms.decls[i].typing = Some(match kind {
                            K::SelectOptionsStmt | K::RangesStmt => {
                                let target = node
                                    .children()
                                    .find(|n| matches!(n.kind(), K::PathExpr | K::TypeName))
                                    .map(|n| {
                                        crate::typeref::TypeRef::Like(
                                            n.text().to_string().to_ascii_uppercase(),
                                        )
                                    })
                                    .unwrap_or(crate::typeref::TypeRef::Unknown);
                                crate::typeref::TypeRef::Table {
                                    row: Box::new(target),
                                    kind: crate::types::TableKind::Standard,
                                    key: crate::types::TableKey::Default,
                                    range: true,
                                    header_line: kind == K::SelectOptionsStmt,
                                }
                            }
                            K::TablesStmt => crate::typeref::TypeRef::Type {
                                name: upper(&t),
                                length: None,
                                decimals: None,
                            },
                            _ => crate::typeref::of_declaration(node),
                        });
                    }
                }
                K::MethodsStmt | K::ClassMethodsStmt => self.method_parameters(node, &mut skip),
                K::FormStmt => {
                    for p in node.children().filter(|n| n.kind() == K::Parameter) {
                        if let Some(t) = first_ident(&p) {
                            skip.push(t.clone());
                            let i = self.declare(&t, DeclKind::Parameter, Owner::Local);
                            self.syms.decls[i].typing = Some(crate::typeref::of_declaration(&p));
                        }
                    }
                }
                K::EventsStmt | K::ClassEventsStmt => {
                    for p in node.children().filter(|n| n.kind() == K::Parameter) {
                        skip.extend(first_ident(&p));
                    }
                }
                // the name a statement defines is no mention
                K::ClassDefinitionStmt
                | K::ClassImplementationStmt
                | K::ClassDeferredStmt
                | K::InterfaceStmt
                | K::InterfaceDeferredStmt
                | K::ReportStmt
                | K::ProgramStmt
                | K::FunctionPoolStmt
                | K::FunctionStmt => {
                    skip.extend(first_ident(node));
                }
                K::ReturnStmt
                    if node.children_with_tokens().any(|e| match e {
                        NodeOrToken::Node(_) => true,
                        NodeOrToken::Token(t) => {
                            significant(&t) && !matches!(t.kind(), K::Keyword | K::Period)
                        }
                    }) =>
                {
                    self.mention(RETURNING.to_string());
                }
                _ => {}
            }
        }
        if kind == K::OpenCursorStmt {
            // abaplint reads only the cursor of `OPEN CURSOR`, not its SELECT
            for e in node.children_with_tokens() {
                match e {
                    NodeOrToken::Token(t) if is_keyword(&t, "FOR") => break,
                    NodeOrToken::Token(t) => self.token(&t, &skip),
                    NodeOrToken::Node(n) => self.mentions_node(&n, &skip),
                }
            }
            return;
        }
        self.mentions(node, &skip);
    }

    fn method_parameters(&mut self, node: &SyntaxNode, skip: &mut Vec<SyntaxToken>) {
        let Some(method) = name_of(node) else { return };
        let tokens: Vec<SyntaxToken> = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(significant)
            .collect();
        let handler = tokens
            .windows(2)
            .any(|w| is_keyword(&w[0], "FOR") && !is_keyword(&w[1], "TESTING"));
        let is_abstract = tokens.iter().any(|t| is_keyword(t, "ABSTRACT"));
        let (class, interface) = match &self.place.context {
            Context::Class(c) => (c.clone(), false),
            Context::Interface(i) => (i.clone(), true),
            Context::Program => return,
        };
        let mut names: Vec<(SyntaxToken, crate::typeref::TypeRef)> = node
            .children()
            .filter(|n| n.kind() == K::Parameter)
            .filter_map(|p| first_ident(&p).map(|t| (t, crate::typeref::of_declaration(&p))))
            .collect();
        let parameters = names.len();
        // `RETURNING VALUE(r)` is no parameter node
        for t in &tokens {
            if t.kind() == K::Ident && prev_sibling_token(t).is_some_and(|p| p.kind() == K::LParen)
            {
                names.push((t.clone(), crate::typeref::of_returning(node, t)));
            }
        }
        for (n, (t, typing)) in names.into_iter().enumerate() {
            skip.push(t.clone());
            let i = self.declare(
                &t,
                DeclKind::Parameter,
                Owner::Member {
                    class: class.clone(),
                    method: Some(method.clone()),
                    interface,
                },
            );
            self.syms.decls[i].handler_parameter = handler;
            self.syms.decls[i].abstract_parameter = is_abstract;
            self.syms.decls[i].returning = n >= parameters;
            self.syms.decls[i].typing = Some(typing);
        }
    }

    /// The names a statement mentions, `FOR` and `LET` with their scopes.
    fn mentions(&mut self, node: &SyntaxNode, skip: &[SyntaxToken]) {
        for e in node.children_with_tokens() {
            match e {
                NodeOrToken::Node(n) => self.mentions_node(&n, skip),
                NodeOrToken::Token(t) => self.token(&t, skip),
            }
        }
    }

    fn mentions_node(&mut self, n: &SyntaxNode, skip: &[SyntaxToken]) {
        match n.kind() {
            K::Name => {}
            K::InlineDecl => {
                if let Some(t) = first_ident(n) {
                    let owner = self.owner();
                    self.declare(&t, DeclKind::Inline, owner);
                }
            }
            K::ConstructorExpr if self.opens_scope(n) => {
                self.scopes.push(HashMap::new());
                self.constructor(n, skip);
                self.scopes.pop();
            }
            K::NamedArg => {
                // the formal parameter name: `meth( name = value )`; in
                // `xsdbool( a = b )` a comparison
                let mut first = !in_boolean_function(n);
                for c in n.children_with_tokens() {
                    match c {
                        NodeOrToken::Token(t) if !significant(&t) => continue,
                        NodeOrToken::Token(t) => {
                            if !(first && t.kind() == K::Ident) {
                                self.token(&t, skip);
                            }
                        }
                        NodeOrToken::Node(c) => self.mentions_node(&c, skip),
                    }
                    first = false;
                }
            }
            _ => self.mentions(n, skip),
        }
    }

    fn opens_scope(&self, n: &SyntaxNode) -> bool {
        n.children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| is_keyword(&t, "FOR") || is_keyword(&t, "LET") || is_keyword(&t, "INIT"))
    }

    /// A constructor expression with `FOR`, `LET` or `INIT`: the names they
    /// declare go into the current (new) scope.
    fn constructor(&mut self, n: &SyntaxNode, skip: &[SyntaxToken]) {
        // what the previous keyword declares: FOR, LET, INIT, GROUPS, OF
        let mut declaring: Option<String> = None;
        for e in n.children_with_tokens() {
            match e {
                NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    let w = upper(&t);
                    declaring = match w.as_str() {
                        "FOR" | "LET" | "INIT" | "GROUPS" => Some(w),
                        "OF" if declaring.as_deref() == Some("GROUPS") => Some(w),
                        "INTO" if declaring.as_deref() == Some("INDEX") => Some(w),
                        "INDEX" => Some(w),
                        _ => None,
                    };
                }
                NodeOrToken::Token(t) => self.token(&t, skip),
                NodeOrToken::Node(c) => {
                    let decl = match declaring.as_deref() {
                        Some("FOR" | "GROUPS" | "OF" | "INTO") => match c.kind() {
                            K::PathExpr => single_ident(&c),
                            K::NamedArg => c
                                .children()
                                .find(|x| x.kind() == K::PathExpr)
                                .as_ref()
                                .and_then(single_ident),
                            _ => None,
                        },
                        Some("LET" | "INIT") if c.kind() == K::NamedArg => c
                            .children()
                            .find(|x| x.kind() == K::PathExpr)
                            .as_ref()
                            .and_then(single_ident),
                        _ => None,
                    };
                    match decl {
                        Some(t) => {
                            self.declare(&t, DeclKind::Expression, Owner::Local);
                            // the value after `=`
                            let mut own = skip.to_vec();
                            own.push(t);
                            self.mentions(&c, &own);
                        }
                        None => self.mentions_node(&c, skip),
                    }
                    if !matches!(declaring.as_deref(), Some("LET" | "INIT")) {
                        declaring = None;
                    }
                }
            }
        }
    }

    fn token(&mut self, t: &SyntaxToken, skip: &[SyntaxToken]) {
        match t.kind() {
            K::Ident => {
                if skip.contains(t) {
                    return;
                }
                let parent = t.parent();
                if parent.as_ref().is_some_and(|p| p.kind() == K::InlineDecl) {
                    return;
                }
                if parent.as_ref().is_some_and(|p| p.kind() == K::PathExpr)
                    && is_template_keyword_value(t)
                {
                    return;
                }
                let typed = in_type_name(t);
                let key = |t: &SyntaxToken| {
                    // `obj->('M')`: the parser keeps the selector of a
                    // dynamic member in the name
                    let mut name = upper(t);
                    if name.len() > 2 && (name.ends_with("->") || name.ends_with("=>")) {
                        name.truncate(name.len() - 2);
                    }
                    if typed {
                        format!("{TYPE_PREFIX}{name}")
                    } else {
                        name
                    }
                };
                let prev = prev_sibling_token(t);
                match prev.as_ref().map(|p| p.kind()) {
                    Some(K::Dash) => {}
                    Some(K::Selector) => {
                        let sel = prev
                            .as_ref()
                            .map(|p| p.text().to_string())
                            .unwrap_or_default();
                        // a method call is no attribute
                        if t.next_sibling_or_token()
                            .and_then(NodeOrToken::into_node)
                            .is_some_and(|n| n.kind() == K::ArgList)
                        {
                            return;
                        }
                        let base = prev
                            .as_ref()
                            .and_then(prev_sibling_token)
                            .filter(|b| b.kind() == K::Ident)
                            .filter(|b| sel == "~" || prev_sibling_token(b).is_none());
                        match base {
                            Some(b) if sel == "->" && b.text().eq_ignore_ascii_case("me") => {
                                self.mention(key(t));
                            }
                            Some(b) if sel == "=>" || sel == "~" => {
                                self.syms.components.insert((upper(&b), key(t)));
                            }
                            _ => {
                                self.syms.components.insert((String::new(), key(t)));
                            }
                        }
                    }
                    _ => self.mention_at(key(t), Some(t)),
                }
            }
            K::Word | K::Opaque => {
                for w in words(t.text()) {
                    self.mention(format!("{TYPE_PREFIX}{w}"));
                    self.mention(w);
                }
            }
            _ => {}
        }
    }
}

/// Whether an identifier names a type: in a type name, but after `LIKE`.
fn in_type_name(t: &SyntaxToken) -> bool {
    let Some(p) = t.parent().filter(|p| p.kind() == K::TypeName) else {
        return false;
    };
    let mut e = p.prev_sibling_or_token();
    while let Some(x) = e {
        match &x {
            NodeOrToken::Token(tok) if !significant(tok) => e = tok.prev_sibling_or_token(),
            NodeOrToken::Token(tok) => return !is_keyword(tok, "LIKE"),
            NodeOrToken::Node(_) => return true,
        }
    }
    // the first part of a type spec: look at the type spec's predecessor
    p.parent()
        .filter(|ts| ts.kind() == K::TypeSpec)
        .and_then(|ts| {
            ts.siblings_with_tokens(rowan::Direction::Prev)
                .skip(1)
                .filter_map(NodeOrToken::into_token)
                .find(significant)
        })
        .is_none_or(|tok| !is_keyword(&tok, "LIKE"))
}

/// Whether a named argument is the condition of `boolc`, `boolx` or
/// `xsdbool`.
fn in_boolean_function(arg: &SyntaxNode) -> bool {
    arg.parent()
        .filter(|l| l.kind() == K::ArgList)
        .and_then(|l| l.parent())
        .filter(|p| p.kind() == K::PathExpr)
        .and_then(|p| first_ident(&p))
        .is_some_and(|f| {
            ["BOOLC", "BOOLX", "XSDBOOL"].contains(&f.text().to_ascii_uppercase().as_str())
        })
}

/// Options of string templates whose value is a keyword:
/// `|{ t TIME = ISO }|`.
const TEMPLATE_KEYWORD_OPTIONS: &[&str] = &[
    "ALIGN",
    "CASE",
    "SIGN",
    "NUMBER",
    "STYLE",
    "TIMESTAMP",
    "DATE",
    "TIME",
    "XSD",
    "ALPHA",
    "ZERO",
];

fn is_template_keyword_value(t: &SyntaxToken) -> bool {
    let Some(path) = t.parent() else { return false };
    if path.parent().is_none_or(|p| p.kind() != K::TemplateEmbed) {
        return false;
    }
    let mut prev = path.prev_sibling_or_token();
    let mut seen_eq = false;
    while let Some(e) = prev {
        match &e {
            NodeOrToken::Token(x) if !significant(x) => {}
            NodeOrToken::Token(x) if !seen_eq && x.text() == "=" => seen_eq = true,
            NodeOrToken::Token(x) if seen_eq => {
                return x.kind() == K::Keyword
                    && TEMPLATE_KEYWORD_OPTIONS
                        .iter()
                        .any(|o| x.text().eq_ignore_ascii_case(o));
            }
            _ => return false,
        }
        prev = e.prev_sibling_or_token();
    }
    false
}

/// The identifier of a path that is only a name (`wa`, `<fs>`).
fn single_ident(path: &SyntaxNode) -> Option<SyntaxToken> {
    let mut tokens = path
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(significant);
    let t = tokens.next()?;
    (t.kind() == K::Ident && tokens.next().is_none()).then_some(t)
}

/// The files whose code shares global data and local classes with `file`:
/// the files of its object, and for programs the includes, also through
/// the main programs that include `file`.
pub fn closure(registry: &crate::Registry, file: crate::FileId) -> Vec<crate::FileId> {
    let mut out: Vec<crate::FileId> = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |f: crate::FileId, out: &mut Vec<crate::FileId>| {
        if seen.insert(f) {
            out.push(f);
        }
    };
    let abap = |f: &crate::FileId| registry.name_of(*f).is_some_and(|n| n.language.is_abap());
    let Some(object) = registry.object_of(file) else {
        return vec![file];
    };
    for f in registry.object(object).files.iter().filter(|f| abap(f)) {
        push(*f, &mut out);
    }
    if registry.object(object).object_type == "PROG" {
        for m in registry.include_graph().mains(file) {
            push(m, &mut out);
        }
        let mut i = 0;
        while i < out.len() {
            let includes: Vec<String> = registry
                .info(out[i])
                .includes
                .iter()
                .map(|r| r.name.clone())
                .collect();
            for name in includes {
                if let Some(o) = registry.find("PROG", &name) {
                    for f in registry.object(o).files.iter().filter(|f| abap(f)) {
                        push(*f, &mut out);
                    }
                }
            }
            i += 1;
        }
    }
    out
}

/// The definition of a class: in `files` (local classes) or a global one.
pub fn find_class<'r>(
    registry: &'r crate::Registry,
    files: &[crate::FileId],
    name: &str,
) -> Option<&'r crate::info::ClassDef> {
    files
        .iter()
        .flat_map(|f| registry.info(*f).classes.iter())
        .find(|c| c.name.is(name))
        .or_else(|| {
            let o = registry.find("CLAS", name)?;
            registry
                .files_of(o)
                .flat_map(|(_, i)| i.classes.iter())
                .find(|c| c.name.is(name))
        })
}

/// Whether class `d` is `c` or inherits from it.
pub fn inherits(registry: &crate::Registry, files: &[crate::FileId], d: &str, c: &str) -> bool {
    let mut name = d.to_string();
    for _ in 0..32 {
        if name.eq_ignore_ascii_case(c) {
            return true;
        }
        match find_class(registry, files, &name).and_then(|x| x.superclass.clone()) {
            Some(s) => name = s,
            None => return false,
        }
    }
    false
}
