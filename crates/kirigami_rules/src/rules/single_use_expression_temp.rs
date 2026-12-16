//! `single_use_expression_temp`: a local variable that only passes the
//! value of an expression on to its single use.

use crate::flow::{
    Initial, Kind, Occurrence, Procedure, Variable, identical_types, initial_declaration, is_reference,
    object_supported, plain_clear, plain_move, single_field,
};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::info::FileInfo;
use kirigami_semantic::symbols::{DeclKind, Owner};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "single_use_expression_temp",
    title: "Single use expression temporary",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `DATA(v) = <expression>.` and `DATA v TYPE t. [CLEAR v.] v = <expression>.` \
                  when `v` is a local variable read exactly once, right in the next statement, as the \
                  source of `y = v.`, the receiver `v->`, an actual importing parameter, \
                  `APPEND v TO`, an operand of a comparison in `IF`, `ELSEIF` or `xsdbool( )`, or an \
                  embedding `|{ v }|`, and moving the expression there neither changes its type nor \
                  the order of evaluation (constant expressions may be read later on every path). \
                  Objects with syntax errors or macros and procedures with dynamic parts are not \
                  checked. The fix removes `v` and writes the expression at the read.",
    bad_example: "DATA(lv_name) = to_upper( iv_name ).\nrv_result = lv_name.",
    good_example: "rv_result = to_upper( iv_name ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SingleUseExpressionTemp {}

/// Constructor expressions that can build the result directly in the target.
const IN_PLACE: &[&str] = &["VALUE", "CORRESPONDING", "COND", "SWITCH", "REDUCE", "FILTER"];
/// Constructor expressions with an explicit type: `KEYWORD type( ... )`.
const CONSTRUCTORS: &[&str] = &[
    "VALUE",
    "CORRESPONDING",
    "COND",
    "SWITCH",
    "REDUCE",
    "FILTER",
    "CONV",
    "EXACT",
    "REF",
];
/// Types that an integer literal converts to without an exception.
const LITERAL_CONVERSIONS: &[&str] = &["I", "INT8", "F", "DECFLOAT16", "DECFLOAT34", "STRING"];
/// Built-in functions whose result type follows the type of the argument.
const NUMERIC_FUNCTIONS: &[&str] = &[
    "ABS", "SIGN", "CEIL", "FLOOR", "TRUNC", "FRAC", "IPOW", "NMAX", "NMIN", "ROUND", "RESCALE",
];
/// Built-in constants.
const BUILTIN_CONSTANTS: &[&str] = &["ABAP_TRUE", "ABAP_FALSE", "ABAP_UNDEFINED", "SPACE", "ME"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placement {
    Move,
    Receiver,
    Parameter,
    Append,
    Comparison,
    Template,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpressionKind {
    Constant,
    Pure,
    Data,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceKind {
    Immutable,
    Local,
    Volatile,
}

pub(crate) struct DataSource {
    pub(crate) kind: SourceKind,
    /// The local variable the source starts with.
    pub(crate) base: Option<usize>,
    /// The private parameter the source starts with, in upper case.
    pub(crate) parameter: Option<String>,
    pub(crate) ty: Type,
}

struct Temp {
    /// The statement that assigns the expression.
    write: usize,
    source: SyntaxNode,
    remove: Vec<usize>,
    /// `DATA v TYPE t.`: the variable has the declared type.
    typed: bool,
}

pub(crate) fn tokens_of(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn first_word(node: &SyntaxNode) -> String {
    node.first_token()
        .map(|t| t.text().to_ascii_uppercase())
        .unwrap_or_default()
}

fn chained(node: &SyntaxNode) -> bool {
    Statement::cast(node.clone()).is_some_and(|s| s.chain().is_some())
}

fn constructor_type(source: &SyntaxNode) -> Option<SyntaxNode> {
    (source.kind() == K::ConstructorExpr)
        .then(|| source.children().find(|n| n.kind() == K::TypeName))
        .flatten()
}

fn constructor_type_text(source: &SyntaxNode) -> Option<String> {
    let name = constructor_type(source)?;
    Some(tokens_of(&name).iter().map(|t| t.text().to_ascii_uppercase()).collect())
}

/// The token is a comparison operator.
fn compare_operator(t: &SyntaxToken) -> bool {
    match t.kind() {
        K::Operator => matches!(t.text(), "=" | "<>" | "><" | "<" | ">" | "<=" | ">=" | "=<" | "=>"),
        K::Keyword => matches!(
            t.text().to_ascii_uppercase().as_str(),
            "EQ" | "NE"
                | "LT"
                | "GT"
                | "LE"
                | "GE"
                | "CO"
                | "CN"
                | "CA"
                | "NA"
                | "CS"
                | "NS"
                | "CP"
                | "NP"
                | "O"
                | "Z"
                | "M"
                | "BYTE-CO"
                | "BYTE-CN"
                | "BYTE-CA"
                | "BYTE-NA"
                | "BYTE-CS"
                | "BYTE-NS"
        ),
        _ => false,
    }
}

/// A call of a built-in function: `lines( tab )`.
pub(crate) fn builtin_call(path: &SyntaxNode, args: &SyntaxNode) -> bool {
    let mut name = None;
    for e in path.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
        if let NodeOrToken::Node(n) = &e
            && n == args
        {
            break;
        }
        name = Some(e);
    }
    let first = path
        .children_with_tokens()
        .find(|e| !e.kind().is_trivia())
        .and_then(NodeOrToken::into_token);
    match (name, first) {
        (Some(NodeOrToken::Token(n)), Some(f)) if n == f => kirigami_semantic::builtin::is_function(n.text()),
        _ => false,
    }
}

/// The function name of a call `name( ... )` without receiver.
fn builtin_name(path: &SyntaxNode, args: &SyntaxNode) -> Option<String> {
    builtin_call(path, args).then(|| first_word(path))
}

/// The method calls in a node: the path and the argument list.
/// `name = value`: the name an identifier (in constructor expressions a
/// path of one), the value the only other node.
fn named_value(arg: &SyntaxNode) -> bool {
    let nodes: Vec<_> = arg.children().collect();
    match nodes.as_slice() {
        [_] => true,
        [name, _] => name.kind() == K::PathExpr && tokens_of(name).len() == 1,
        _ => false,
    }
}

fn calls(node: &SyntaxNode) -> Vec<(SyntaxNode, SyntaxNode)> {
    node.descendants()
        .filter(|n| n.kind() == K::ArgList)
        .filter_map(|a| a.parent().filter(|p| p.kind() == K::PathExpr).map(|p| (p, a)))
        .collect()
}

pub(crate) struct Checker<'a, 'b, 'c> {
    pub(crate) p: &'a Procedure<'b>,
    pub(crate) ft: &'a FileTyper<'c, 'c>,
    pub(crate) info: &'a FileInfo,
}

impl Checker<'_, '_, '_> {
    pub(crate) fn local_of(&self, token: &SyntaxToken) -> Option<usize> {
        self.p
            .locals
            .iter()
            .position(|v| v.occurrences.iter().any(|o| &o.token == token))
    }

    /// The current method: class and method name in upper case.
    pub(crate) fn method(&self) -> Option<(String, String)> {
        let name = self
            .p
            .block
            .children()
            .find(|n| n.kind() == K::MethodStmt)?
            .children()
            .find(|n| n.kind() == K::Name)?
            .text()
            .to_string()
            .trim()
            .to_ascii_uppercase();
        let class = self
            .p
            .block
            .ancestors()
            .find(|n| n.kind() == K::ClassImplementationBlock)?
            .children()
            .find(|n| n.kind() == K::ClassImplementationStmt)?
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|t| t.kind() == K::Ident)?
            .text()
            .to_ascii_uppercase();
        Some((class, name))
    }

    /// A pass-by-value or `RETURNING` parameter of the current method.
    pub(crate) fn value_parameter(&self, name: &str) -> bool {
        let Some((class, method)) = self.method() else { return false };
        let Some(c) = self.info.classes.iter().find(|c| c.name.name.eq_ignore_ascii_case(&class)) else {
            return false;
        };
        let Some(m) = c.methods.iter().find(|m| m.name.name.eq_ignore_ascii_case(&method)) else {
            return false;
        };
        m.parameters
            .iter()
            .any(|p| p.by_value && p.name.name.trim_start_matches('!').eq_ignore_ascii_case(name))
    }

    /// Memory only this procedure reaches: a local variable that does not
    /// escape, or a pass-by-value or `RETURNING` parameter of the method.
    fn private_token(&self, token: &SyntaxToken) -> bool {
        if let Some(i) = self.local_of(token) {
            return !self.p.locals[i].escapes() && self.p.locals[i].decl.kind != DeclKind::Static;
        }
        let name = token.text().trim_start_matches('!').to_ascii_uppercase();
        if self.p.locals.iter().any(|v| v.decl.name == name) || !self.value_parameter(&name) {
            return false;
        }
        // a local declaration of the same name hides the parameter
        if self
            .info
            .symbols
            .decls
            .iter()
            .any(|d| d.owner == Owner::Local && d.name == name && self.contains(d.span))
        {
            return false;
        }
        self.p.name_occurrences(&name).iter().all(|o| o.kind != Kind::Escape)
    }

    fn contains(&self, span: Span) -> bool {
        let r = self.p.block.text_range();
        u32::from(r.start()) <= span.start && span.end <= u32::from(r.end())
    }

    /// A constant: `CONSTANTS`, a constant of the class, `me` or a built-in
    /// constant.
    pub(crate) fn immutable(&self, token: &SyntaxToken, class: Option<&str>) -> bool {
        let name = token.text().to_ascii_uppercase();
        if class.is_none() {
            if BUILTIN_CONSTANTS.contains(&name.as_str()) {
                return true;
            }
            if let Some(d) = self
                .info
                .symbols
                .decls
                .iter()
                .find(|d| d.refs.contains(&token_span(token)))
            {
                return d.kind == DeclKind::Constant;
            }
        }
        let class = match class {
            Some(c) => c.to_string(),
            None => match self.method() {
                Some((c, _)) => c,
                None => return false,
            },
        };
        self.info
            .classes
            .iter()
            .filter(|c| c.name.name.eq_ignore_ascii_case(&class))
            .any(|c| c.constants.iter().any(|k| k.name.name.eq_ignore_ascii_case(&name)))
    }

    /// A field, attribute or component chain without calls: what it is.
    pub(crate) fn data_source(&self, source: &SyntaxNode) -> Option<DataSource> {
        if source.kind() != K::PathExpr {
            return None;
        }
        let elements: Vec<_> = source.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
        let tokens: Vec<SyntaxToken> = elements.iter().filter_map(|e| e.clone().into_token()).collect();
        if tokens.len() != elements.len()
            || tokens.is_empty()
            || tokens[0].kind() != K::Ident
            || tokens[0].text().starts_with('<')
        {
            return None;
        }
        // name, separator, name, ...
        for (i, t) in tokens.iter().enumerate() {
            let separator = matches!(t.text(), "-" | "->" | "=>");
            if (i % 2 == 1) != separator || (i % 2 == 0 && t.kind() != K::Ident) {
                return None;
            }
        }
        if tokens.len() % 2 == 0 {
            return None;
        }
        let (first, next, class) = if tokens.len() >= 3 && tokens[1].text() == "=>" {
            (&tokens[2], 3, Some(tokens[0].text().to_ascii_uppercase()))
        } else {
            (&tokens[0], 1, None)
        };
        let first_name = first.text().to_ascii_uppercase();
        if class.is_none() && matches!(first_name.as_str(), "SY" | "SYST") {
            return None;
        }
        let deref = tokens[next..].iter().any(|t| t.text() == "->");
        if tokens[next..].iter().any(|t| t.text() == "=>") {
            return None;
        }
        let ty = self.ft.type_of(source);
        if ty.is_generic() || ty.is_unknown() || matches!(&ty, Type::Table(t) if t.header_line) {
            return None;
        }
        let local = if next == 1 { self.local_of(first) } else { None };
        let kind = if !deref && self.immutable(first, class.as_deref()) {
            SourceKind::Immutable
        } else if !deref && (local.is_some() || (next == 1 && self.private_token(first))) {
            SourceKind::Local
        } else {
            SourceKind::Volatile
        };
        let parameter = (kind == SourceKind::Local && local.is_none()).then(|| first.text().trim_start_matches('!').to_ascii_uppercase());
        Some(DataSource { kind, base: local, parameter, ty })
    }

    /// A literal, a string template without embeddings, or
    /// `CONV t( literal )` that cannot raise an exception.
    fn constant(&self, source: &SyntaxNode) -> bool {
        match source.kind() {
            K::Literal => true,
            K::TemplateExpr => !source.children().any(|n| n.kind() == K::TemplateEmbed),
            K::ConstructorExpr if first_word(source) == "CONV" => {
                let Some(ty) = constructor_type_text(source) else { return false };
                let inner: Vec<_> = source.children().filter(|n| n.kind() != K::TypeName).collect();
                let [literal] = inner.as_slice() else { return false };
                let tokens = tokens_of(literal);
                literal.kind() == K::Literal
                    && tokens.len() == 1
                    && LITERAL_CONVERSIONS.contains(&ty.as_str())
                    && (tokens[0].kind() == K::Number || ty == "STRING")
            }
            _ => false,
        }
    }

    /// The type of a private variable, a constant or a literal.
    fn operand_type(&self, operand: &SyntaxNode) -> Option<Type> {
        if tokens_of(operand).len() != 1 {
            return None;
        }
        match operand.kind() {
            K::Literal => literal_type(operand),
            K::PathExpr => {
                let token = single_field(operand)?;
                (self.immutable(&token, None) || self.private_token(&token)).then(|| self.ft.type_of(operand))
            }
            _ => None,
        }
    }

    fn pure_operand(&self, operand: &SyntaxNode) -> bool {
        match operand.kind() {
            K::Literal => true,
            K::PathExpr => {
                tokens_of(operand).len() == 1
                    && single_field(operand).is_some_and(|t| self.immutable(&t, None) || self.private_token(&t))
            }
            K::TemplateExpr => operand.children().filter(|n| n.kind() == K::TemplateEmbed).all(|e| {
                let inner: Vec<_> = e.children().collect();
                let plain = !e
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| !t.kind().is_trivia());
                matches!(inner.as_slice(), [n] if plain && self.operand_type(n).is_some())
            }),
            _ => false,
        }
    }

    fn pure_condition(&self, cond: &SyntaxNode) -> bool {
        match cond.kind() {
            K::LogicalExpr | K::ParenExpr | K::NotExpr => cond.children().all(|c| self.pure_condition(&c)),
            K::ComparisonExpr => {
                let operands: Vec<_> = cond.children().collect();
                let words: Vec<SyntaxToken> = cond
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .filter(|t| !t.kind().is_trivia())
                    .collect();
                let types: Vec<Option<Type>> = operands.iter().map(|o| self.operand_type(o)).collect();
                if types.iter().any(Option::is_none) {
                    return false;
                }
                let upper: Vec<String> = words.iter().map(|t| t.text().to_ascii_uppercase()).collect();
                let operator = words.iter().any(compare_operator);
                if operands.len() == 1
                    && upper.iter().any(|w| w == "IS")
                    && !upper.last().is_some_and(|w| w == "SUPPLIED" || w == "REQUESTED")
                    && !operator
                {
                    return true;
                }
                if let [Some(a), Some(b)] = types.as_slice()
                    && operator
                    && words.len() == 1
                {
                    return identical_types(a, b) || (is_reference(a) && is_reference(b));
                }
                false
            }
            _ => false,
        }
    }

    /// `xsdbool( cond )` / `boolc( cond )`: the condition.
    fn boolean_function(source: &SyntaxNode) -> Option<SyntaxNode> {
        if source.kind() != K::PathExpr {
            return None;
        }
        let children: Vec<_> = source.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
        let [NodeOrToken::Token(name), NodeOrToken::Node(args)] = children.as_slice() else { return None };
        if !matches!(name.text().to_ascii_uppercase().as_str(), "XSDBOOL" | "BOOLC") || args.kind() != K::ArgList {
            return None;
        }
        let inner: Vec<_> = args.children().collect();
        match inner.as_slice() {
            [c] if matches!(c.kind(), K::LogicalExpr | K::ComparisonExpr | K::NotExpr | K::ParenExpr | K::NamedArg) => {
                Some(c.clone())
            }
            _ => None,
        }
    }

    /// Reads only private variables and constants and cannot raise an
    /// exception.
    fn pure(&self, source: &SyntaxNode) -> bool {
        if source.kind() == K::BinaryExpr && is_concatenation(source) {
            let operands: Vec<_> = source.children().collect();
            return operands.iter().all(|o| {
                if o.kind() == K::BinaryExpr {
                    self.pure(o)
                } else {
                    self.pure_operand(o)
                }
            });
        }
        if let Some(cond) = Self::boolean_function(source) {
            if cond.kind() == K::NamedArg {
                // `xsdbool( a = b )`
                let parts: Vec<_> = cond.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                let (Some(NodeOrToken::Token(left)), Some(NodeOrToken::Node(right))) = (parts.first(), parts.last())
                else {
                    return false;
                };
                let left_type = (self.immutable(left, None) || self.private_token(left))
                    .then(|| self.ft.variable(left.text(), &cond));
                let right_type = self.operand_type(right);
                return match (left_type, right_type) {
                    (Some(a), Some(b)) => identical_types(&a, &b) || (is_reference(&a) && is_reference(&b)),
                    _ => false,
                };
            }
            return self.pure_condition(&cond);
        }
        self.pure_operand(source)
    }

    fn kind(&self, source: &SyntaxNode) -> ExpressionKind {
        let data = self.data_source(source);
        if self.constant(source) || data.as_ref().is_some_and(|d| d.kind == SourceKind::Immutable) {
            ExpressionKind::Constant
        } else if data.as_ref().is_some_and(|d| {
            d.kind == SourceKind::Local && d.base.is_none_or(|b| !self.p.locals[b].escapes())
        }) || self.pure(source)
        {
            ExpressionKind::Pure
        } else if data.is_some() {
            ExpressionKind::Data
        } else {
            ExpressionKind::Other
        }
    }

    /// The type does not depend on where the expression is assigned to.
    fn target_independent(&self, source: &SyntaxNode) -> bool {
        if self.constant(source) {
            return true;
        }
        let word = first_word(source);
        if (source.kind() == K::ConstructorExpr && matches!(word.as_str(), "CONV" | "EXACT"))
            || constructor_type_text(source).as_deref() == Some("#")
            || (source.kind() == K::ConstructorExpr && constructor_type(source).is_none())
            || source
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .any(|t| arithmetic(&t) || t.text().to_ascii_uppercase().starts_with("BIT-"))
            || !concatenation_only(source)
        {
            return false;
        }
        for (path, args) in calls(source) {
            if let Some(name) = builtin_name(&path, &args)
                && NUMERIC_FUNCTIONS.contains(&name.as_str())
            {
                return false;
            }
            if path.descendants().any(|n| n.kind() == K::Dynamic) {
                return false;
            }
        }
        true
    }

    /// The static type of an expression whose type does not depend on
    /// where it is used.
    fn expression_type(&self, source: &SyntaxNode) -> Option<Type> {
        if let Some(cond) = Self::boolean_function(source) {
            let _ = cond;
            return Some(if first_word(source) == "XSDBOOL" {
                Type::Char(1)
            } else {
                Type::String
            });
        }
        match source.kind() {
            K::BinaryExpr if is_concatenation(source) => Some(Type::String),
            K::Literal => literal_type(source),
            K::TemplateExpr => Some(Type::String),
            K::PathExpr => {
                if let Some(d) = self.data_source(source) {
                    return Some(d.ty);
                }
                // a method call, optionally followed by ->attribute
                let elements: Vec<_> = source.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                let last_args = elements.iter().rposition(|e| e.kind() == K::ArgList)?;
                let rest = &elements[last_args + 1..];
                let ok = match rest {
                    [] => true,
                    [NodeOrToken::Token(s), NodeOrToken::Token(n)] => s.text() == "->" && n.kind() == K::Ident,
                    _ => false,
                };
                if !ok || source.descendants().any(|n| matches!(n.kind(), K::TableExpr | K::Dynamic)) {
                    return None;
                }
                if let NodeOrToken::Node(args) = &elements[last_args]
                    && let Some(name) = builtin_name(source, args)
                    && NUMERIC_FUNCTIONS.contains(&name.as_str())
                {
                    return None;
                }
                let ty = self.ft.type_of(source);
                (!ty.is_unknown() && !ty.is_void()).then_some(ty)
            }
            _ => None,
        }
    }

    /// `VALUE t( )`, `NEW c( )` and `CAST c( )` with an explicit type: the
    /// type name and whether it is a reference.
    fn constructed_type(&self, source: &SyntaxNode) -> Option<(String, bool)> {
        if source.kind() != K::ConstructorExpr {
            return None;
        }
        let word = first_word(source);
        let name = constructor_type_text(source)?;
        match word.as_str() {
            "NEW" | "CAST" => Some((name, true)),
            "REF" => None,
            w if CONSTRUCTORS.contains(&w) => Some((name, false)),
            _ => None,
        }
    }

    /// The type name of `DATA v TYPE t.`, `DATA v TYPE REF TO t.` or
    /// `DATA(v) = VALUE t( ).`
    fn declared_type(&self, v: &Variable<'_>) -> Option<(String, bool)> {
        let declaration = &self.p.statements[v.declaration].node;
        if initial_declaration(self.p, v) == Some(Initial::Value) {
            return self.constructed_type(&plain_move(declaration)?.2);
        }
        let decl = declaration.children().find(|n| n.kind() == K::Declaration)?;
        let spec = decl.children().find(|n| n.kind() == K::TypeSpec)?;
        let words: Vec<String> = decl
            .children_with_tokens()
            .filter(|e| !e.kind().is_trivia())
            .skip(1)
            .flat_map(|e| match e {
                NodeOrToken::Token(t) => vec![t.text().to_ascii_uppercase()],
                NodeOrToken::Node(n) => tokens_of(&n).iter().map(|t| t.text().to_ascii_uppercase()).collect(),
            })
            .collect();
        let name = spec.children().find(|n| n.kind() == K::TypeName)?;
        let name: String = tokens_of(&name).iter().map(|t| t.text().to_ascii_uppercase()).collect();
        let words = words.join(" ");
        if words == format!("TYPE {name}") {
            Some((name, false))
        } else if words == format!("TYPE REF TO {name}") {
            Some((name, true))
        } else {
            None
        }
    }

    fn same_type(&self, v: &Variable<'_>, temp: &Temp, ty: &Type) -> bool {
        if let Some(e) = self.expression_type(&temp.source) {
            return identical_types(&e, ty);
        }
        match (self.declared_type(v), self.constructed_type(&temp.source)) {
            (Some(d), Some(c)) => c.0 != "#" && c == d,
            _ => false,
        }
    }

    /// Constructor expressions that build their result directly in the
    /// target are only inlined into a new variable, or a local variable
    /// that they do not read and nothing else reaches.
    fn no_aliasing(&self, source: &SyntaxNode, target: &SyntaxNode) -> bool {
        if source.kind() != K::ConstructorExpr
            || !IN_PLACE.contains(&first_word(source).as_str())
            || target.kind() == K::InlineDecl
        {
            return true;
        }
        let Some(token) = single_field(target) else { return false };
        let Some(local) = self.local_of(&token) else { return false };
        let v = &self.p.locals[local];
        if v.escapes() {
            return false;
        }
        !tokens_of(source).iter().any(|t| v.occurrences.iter().any(|o| &o.token == t))
    }

    fn type_matches(&self, v: &Variable<'_>, temp: &Temp, statement: &SyntaxNode, placement: Placement) -> bool {
        let use_ = if placement == Placement::Move { plain_move(statement) } else { None };
        if let Some((target, _, _)) = &use_
            && !self.no_aliasing(&temp.source, target)
        {
            return false;
        }
        if !temp.typed {
            return true;
        }
        let ty = self.ft.decl_type(v.decl);
        let independent = self.target_independent(&temp.source);
        let Some((target, _, _)) = use_ else {
            return independent && self.same_type(v, temp, &ty);
        };
        let inline = target.kind() == K::InlineDecl;
        if independent {
            if self.same_type(v, temp, &ty) {
                return true;
            }
            // an up cast into v, and v into y, is an up cast into y
            let reference = match self.expression_type(&temp.source) {
                Some(e) => is_reference(&e),
                None => self.constructed_type(&temp.source).is_some_and(|c| c.1 && c.0 != "#"),
            };
            return !inline && reference && is_reference(&ty);
        }
        if inline || !crate::flow::plain_target(&target) {
            return false;
        }
        let target_type = self.ft.type_of(&target);
        identical_types(&target_type, &ty)
    }

    /// Where the read is.
    fn placement(&self, statement: &SyntaxNode, token: &SyntaxToken) -> Option<Placement> {
        if chained(statement) {
            return None;
        }
        if let Some((_, op, source)) = plain_move(statement)
            && op == "="
            && single_field(&source).is_some_and(|t| &t == token)
        {
            return Some(Placement::Move);
        }
        // not in a target
        let stmt = Statement::cast(statement.clone())?;
        let targets = crate::util::write_targets(&stmt);
        let targets2 = crate::flow::statement_targets(statement);
        let start = token.text_range().start();
        if targets
            .iter()
            .chain(targets2.iter())
            .any(|t| t.text_range().contains(start))
        {
            return None;
        }
        if statement.kind() == K::CallMethodStmt
            && statement
                .children()
                .find(|n| n.kind() == K::PathExpr)
                .is_some_and(|n| n.text_range().contains(start))
        {
            return None;
        }
        let next = crate::flow::next_significant(token);
        if next.as_ref().is_some_and(|t| t.text() == "->") {
            let after = next.as_ref().and_then(crate::flow::next_significant);
            return if after.is_some_and(|t| t.text() == "*") {
                None
            } else {
                Some(Placement::Receiver)
            };
        }
        let parent = token.parent()?;
        // `xsdbool( v = x )` is read as a named argument
        if parent.kind() == K::NamedArg
            && parent.first_token().as_ref() == Some(token)
            && let Some(args) = parent.parent()
            && args.kind() == K::ArgList
            && let Some(path) = args.parent()
            && Self::boolean_function(&path).is_some()
        {
            return Some(Placement::Comparison);
        }
        if parent.kind() != K::PathExpr || tokens_of(&parent).len() != 1 {
            return None;
        }
        let source = parent;
        let above = source.parent()?;
        if &above == statement {
            // `APPEND v TO`, not `APPEND LINES OF v TO`
            let first_operand = statement
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .nth(1)
                .and_then(NodeOrToken::into_node);
            return (statement.kind() == K::AppendStmt && first_operand.as_ref() == Some(&source))
                .then_some(Placement::Append);
        }
        match above.kind() {
            K::TemplateEmbed => return Some(Placement::Template),
            K::ComparisonExpr => {
                let operator = above
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| compare_operator(&t));
                if !operator {
                    return None;
                }
                let mut owner = above.parent()?;
                while matches!(owner.kind(), K::LogicalExpr | K::NotExpr | K::ParenExpr) {
                    owner = owner.parent()?;
                }
                if &owner == statement {
                    return matches!(statement.kind(), K::IfStmt | K::ElseIfStmt).then_some(Placement::Comparison);
                }
                if owner.kind() == K::ArgList
                    && let Some(path) = owner.parent()
                    && Self::boolean_function(&path).is_some()
                {
                    return Some(Placement::Comparison);
                }
                return None;
            }
            _ => {}
        }
        self.formal_parameter(statement, &source).then_some(Placement::Parameter)
    }

    /// The operand is a complete actual parameter for an importing
    /// parameter: `m( v )`, `m( p = v )`, `CALL METHOD m EXPORTING p = v`,
    /// `NEW c( p = v )` or `CREATE OBJECT o EXPORTING p = v`.
    fn formal_parameter(&self, statement: &SyntaxNode, source: &SyntaxNode) -> bool {
        let Some(parent) = source.parent() else { return false };
        let call_args = |args: &SyntaxNode| {
            args.kind() == K::ArgList && args.parent().is_some_and(|p| p.kind() == K::PathExpr)
        };
        match parent.kind() {
            // m( v ): the only argument
            K::ArgList => call_args(&parent) && parent.children().count() == 1,
            K::ConstructorExpr => first_word(&parent) == "NEW" && parent.children().filter(|n| n.kind() != K::TypeName).count() == 1,
            K::NamedArg => {
                // the value, not the name
                if parent.children().last().as_ref() != Some(source) || !named_value(&parent) {
                    return false;
                }
                let Some(list) = parent.parent() else { return false };
                match list.kind() {
                    K::ArgList => call_args(&list),
                    K::ConstructorExpr => first_word(&list) == "NEW",
                    K::ParamGroup => {
                        if !list.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("EXPORTING")) {
                            return false;
                        }
                        let Some(owner) = list.parent() else { return false };
                        (call_args(&owner))
                            || (&owner == statement
                                && matches!(statement.kind(), K::CallMethodStmt | K::CreateObjectStmt))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// The variables read by the expression are not changed by the
    /// statement that reads the temporary, except as the target of a move.
    fn not_written_in(&self, source: &SyntaxNode, statement: usize) -> bool {
        let node = &self.p.statements[statement].node;
        let target = plain_move(node).map(|m| m.0);
        for t in tokens_of(source).iter().filter(|t| t.kind() == K::Ident) {
            let occurrences: Vec<Occurrence> = match self.local_of(t) {
                Some(i) => self.p.locals[i].occurrences.clone(),
                None => {
                    if crate::flow::next_significant(t).is_some_and(|n| n.text() == "(") {
                        continue;
                    }
                    self.p.name_occurrences(t.text())
                }
            };
            if occurrences.iter().any(|o| {
                o.statement == statement
                    && o.kind != Kind::Read
                    && !target.as_ref().is_some_and(|tg| tg.text_range().contains(o.token.text_range().start()))
            }) {
                return false;
            }
        }
        true
    }

    /// Nothing evaluated before the token in the statement can run other
    /// code, raise an exception or read data that other code changes.
    fn evaluated_first(&self, statement: &SyntaxNode, token: &SyntaxToken) -> bool {
        let position = token.text_range().start();
        let before = |n: &SyntaxNode| tokens_of(n).last().is_some_and(|t| t.text_range().start() < position);
        for n in statement.descendants() {
            let risky = match n.kind() {
                K::ArgList | K::TableExpr => true,
                K::ConstructorExpr => matches!(first_word(&n).as_str(), "NEW" | "CAST")
                    || (CONSTRUCTORS.contains(&first_word(&n).as_str()) && constructor_type(&n).is_some()),
                K::BinaryExpr => n
                    .children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|t| arithmetic(&t)),
                _ => false,
            };
            if risky && before(&n) {
                return false;
            }
        }
        if statement
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .any(|t| t.text() == "*" && t.text_range().start() < position && t.prev_token().is_some_and(|p| p.text() == "->"))
        {
            return false;
        }
        let mut target = plain_move(statement).map(|m| m.0);
        if statement.kind() == K::CallMethodStmt {
            // the method of CALL METHOD is no data reference
            target = statement.children().find(|n| n.kind() == K::PathExpr);
        }
        if statement.kind() == K::CreateObjectStmt {
            target = statement.children().find(|n| n.kind() == K::PathExpr);
            if target.as_ref().is_none_or(|t| tokens_of(t).len() != 1) {
                return false;
            }
        }
        let tokens = tokens_of(statement);
        for (i, t) in tokens.iter().enumerate() {
            if t.text_range().start() >= position {
                break;
            }
            if target.as_ref().is_some_and(|tg| tg.text_range().contains(t.text_range().start())) {
                continue;
            }
            if !self.data_reference(t) {
                continue;
            }
            let private = self.immutable(t, None) || self.private_token(t);
            // a reference only to call a known method: `v->m( ... token ... )`
            let attribute = tokens.get(i + 1).is_some_and(|n| n.text() == "->")
                && !tokens.get(i + 2).is_some_and(|m| {
                    tokens.get(i + 3).is_some_and(|n| n.text() == "(") && self.known_method(t, m, statement)
                });
            if !private || attribute {
                return false;
            }
        }
        true
    }

    /// `v->m`: the method `m` of the static type of `v` is known.
    fn known_method(&self, v: &SyntaxToken, m: &SyntaxToken, at: &SyntaxNode) -> bool {
        match self.ft.variable(v.text(), at) {
            Type::ObjectRef(c) => self.ft.typer.method_parameters(&c, m.text()).is_some(),
            _ => false,
        }
    }

    /// The token reads or writes a data object: an identifier that is not a
    /// keyword-like name, method, type or parameter name.
    fn data_reference(&self, t: &SyntaxToken) -> bool {
        if t.kind() != K::Ident {
            return false;
        }
        let Some(parent) = t.parent() else { return false };
        match parent.kind() {
            // the parameter name in `NEW c( p = v )`
            K::PathExpr
                if parent.parent().is_some_and(|a| a.kind() == K::NamedArg && a.first_child().as_ref() == Some(&parent))
                    && named_value(&parent.parent().unwrap())
                    && parent.parent().unwrap().children().count() == 2 =>
            {
                false
            }
            K::PathExpr => {
                // the first name of a path, not a component or method
                let previous = t.prev_token().filter(|p| p.text_range().end() == t.text_range().start());
                if previous.is_some_and(|p| matches!(p.text(), "-" | "->" | "=>" | "~")) {
                    return false;
                }
                if crate::flow::next_significant(t).is_some_and(|n| matches!(n.text(), "(" | "=>")) {
                    return false;
                }
                // `intf~meth( )` is a call, `intf~attr` an attribute
                if let Some(n) = crate::flow::next_significant(t)
                    && n.text() == "~"
                {
                    let after = crate::flow::next_significant(&n).and_then(|m| crate::flow::next_significant(&m));
                    return after.is_none_or(|a| a.text() != "(");
                }
                true
            }
            _ => false,
        }
    }

    /// The token is evaluated whenever the statement is.
    fn always_evaluated(&self, statement: &SyntaxNode, token: &SyntaxToken) -> bool {
        let position = token.text_range().start();
        for node in token.parent_ancestors().take_while(|a| a != statement) {
            match node.kind() {
                K::ConstructorExpr => {
                    let word = first_word(&node);
                    if CONSTRUCTORS.contains(&word.as_str()) && constructor_type(&node).is_some() {
                        return false;
                    }
                    if node.children_with_tokens().filter_map(NodeOrToken::into_token).any(|t| {
                        matches!(t.text().to_ascii_uppercase().as_str(), "FOR" | "LET")
                    }) {
                        return false;
                    }
                }
                K::LogicalExpr => {
                    if node.children_with_tokens().filter_map(NodeOrToken::into_token).any(|t| {
                        t.text_range().start() < position
                            && matches!(t.text().to_ascii_uppercase().as_str(), "AND" | "OR" | "EQUIV")
                    }) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// The statement neither calls nor writes data that others reach.
    pub(crate) fn call_free(&self, node: &SyntaxNode) -> bool {
        let ok = matches!(
            node.kind(),
            K::AssignmentStmt
                | K::MoveStmt
                | K::DataStmt
                | K::ClearStmt
                | K::FreeStmt
                | K::AppendStmt
                | K::InsertInternalStmt
                | K::ModifyInternalStmt
                | K::DeleteInternalStmt
                | K::ReadTableStmt
                | K::SortStmt
                | K::ConcatenateStmt
                | K::CondenseStmt
                | K::SplitStmt
                | K::TranslateStmt
                | K::ReplaceStmt
                | K::FindStmt
                | K::ShiftStmt
                | K::CollectStmt
                | K::DescribeStmt
                | K::FieldSymbolStmt
                | K::ConstantsStmt
                | K::TypesStmt
                | K::UnassignStmt
                | K::IfStmt
                | K::ElseIfStmt
                | K::ElseStmt
                | K::EndIfStmt
                | K::CaseStmt
                | K::WhenStmt
                | K::WhenOthersStmt
                | K::EndCaseStmt
                | K::DoStmt
                | K::EndDoStmt
                | K::WhileStmt
                | K::EndWhileStmt
                | K::LoopStmt
                | K::EndLoopStmt
                | K::CheckStmt
                | K::ExitStmt
                | K::ContinueStmt
                | K::ReturnStmt
                | K::TryStmt
                | K::CatchStmt
                | K::CleanupStmt
                | K::EndTryStmt
        );
        ok && calls(node).iter().all(|(p, a)| builtin_call(p, a))
            && !node
                .descendants()
                .any(|n| n.kind() == K::ConstructorExpr && first_word(&n) == "NEW")
    }

    /// Writes only private variables.
    fn writes_only_private(&self, node: &SyntaxNode) -> bool {
        let Some(stmt) = Statement::cast(node.clone()) else { return false };
        let mut targets = crate::util::write_targets(&stmt);
        targets.extend(crate::flow::statement_targets(node));
        for target in targets {
            if target.kind() == K::InlineDecl {
                continue;
            }
            let tokens = tokens_of(&target);
            let Some(first) = tokens.first() else { return false };
            if first.kind() != K::Ident || tokens.iter().any(|t| t.text() == "->" || t.text() == "=>") {
                return false;
            }
            if !self.private_token(first) {
                return false;
            }
        }
        true
    }

    /// The class and method a call path names: `m(`, `me->m(`,
    /// `ref->m(` or `class=>m(`.
    fn called_method(&self, path: &[SyntaxToken], at: &SyntaxNode) -> Option<(String, String)> {
        match path {
            [m] => Some((self.method()?.0, m.text().to_ascii_uppercase())),
            [v, sep, m] if sep.text() == "->" => match self.ft.variable(v.text(), at) {
                Type::ObjectRef(c) => Some((c.to_string(), m.text().to_ascii_uppercase())),
                _ if v.text().eq_ignore_ascii_case("ME") => Some((self.method()?.0, m.text().to_ascii_uppercase())),
                _ => None,
            },
            [c, sep, m] if sep.text() == "=>" => Some((c.text().to_ascii_uppercase(), m.text().to_ascii_uppercase())),
            _ => None,
        }
    }

    /// The parameter `name` (or the default importing parameter) of a
    /// method is passed by value.
    fn by_value_parameter(&self, class: &str, method: &str, name: Option<&str>) -> bool {
        let Some(params) = self.ft.typer.method_parameters(class, method) else { return false };
        let mut importing = Vec::new();
        let mut preferred = None;
        for (file, d) in &params {
            let info = self.ft.typer.registry.info(*file);
            for m in info.classes.iter().flat_map(|c| c.methods.iter()) {
                if let Some(p) = m.parameters.iter().find(|p| p.name.span == d.span) {
                    if p.direction == kirigami_semantic::info::ParamDirection::Importing {
                        importing.push(p);
                    }
                    if m.preferred.is_some() {
                        preferred.clone_from(&m.preferred);
                    }
                }
            }
        }
        let upper = |p: &kirigami_semantic::info::MethodParam| p.name.name.trim_start_matches('!').to_ascii_uppercase();
        let formal = match name {
            Some(n) => Some(n.trim_start_matches('!').to_ascii_uppercase()),
            None if importing.len() == 1 => Some(upper(importing[0])),
            None if preferred.is_some() => preferred,
            None => {
                let required: Vec<_> = importing.iter().filter(|p| !p.optional).collect();
                (required.len() == 1).then(|| upper(required[0]))
            }
        };
        let Some(formal) = formal else { return false };
        importing.iter().any(|p| upper(p) == formal && p.by_value)
    }

    /// The read is the actual parameter of a pass-by-value parameter of
    /// the only method the statement calls.
    pub(crate) fn passed_by_value(&self, statement: &SyntaxNode, token: &SyntaxToken) -> bool {
        if !matches!(statement.kind(), K::CallStmt | K::CallMethodStmt) && plain_move(statement).is_none() {
            return false;
        }
        let Some(source) = token.parent().filter(|p| p.kind() == K::PathExpr) else { return false };
        if tokens_of(&source).len() != 1 {
            return false;
        }
        let Some(parent) = source.parent() else { return false };
        let in_call = |args: &SyntaxNode| args.kind() == K::ArgList && args.parent().is_some_and(|p| p.kind() == K::PathExpr);
        let (call, name): (SyntaxNode, Option<String>) = match parent.kind() {
            K::ArgList if in_call(&parent) && parent.children().count() == 1 => (parent.parent().unwrap(), None),
            K::NamedArg => {
                if parent.children().last().as_ref() != Some(&source) || !named_value(&parent) {
                    return false;
                }
                let Some(n) = parent.first_token().filter(|t| t.kind() == K::Ident) else { return false };
                let Some(list) = parent.parent() else { return false };
                let name = Some(n.text().to_string());
                match list.kind() {
                    K::ArgList if in_call(&list) => (list.parent().unwrap(), name),
                    K::ParamGroup if list.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("EXPORTING")) => {
                        let Some(owner) = list.parent() else { return false };
                        if in_call(&owner) {
                            (owner.parent().unwrap(), name)
                        } else if &owner == statement && statement.kind() == K::CallMethodStmt {
                            (owner, name)
                        } else {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
            _ => return false,
        };
        let path: Vec<SyntaxToken> = if call.kind() == K::CallMethodStmt {
            let Some(p) = call.children().find(|c| c.kind() == K::PathExpr) else { return false };
            let t: Vec<_> = p.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
            if t.iter().any(|e| e.as_node().is_some()) {
                return false;
            }
            t.into_iter().filter_map(NodeOrToken::into_token).collect()
        } else {
            let mut t = Vec::new();
            for e in call.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
                match e {
                    NodeOrToken::Token(tok) => t.push(tok),
                    NodeOrToken::Node(n) if n.kind() == K::ArgList => break,
                    NodeOrToken::Node(_) => return false,
                }
            }
            t
        };
        let Some((class, method)) = self.called_method(&path, statement) else { return false };
        if !self.by_value_parameter(&class, &method, name.as_deref()) {
            return false;
        }
        if statement.descendants().any(|n| n.kind() == K::ConstructorExpr && first_word(&n) == "NEW") {
            return false;
        }
        calls(statement)
            .iter()
            .all(|(p, a)| p == &call || builtin_call(p, a))
    }

    pub(crate) fn unchanged_between(&self, source: &DataSource, from: usize, to: usize, read: &SyntaxToken) -> bool {
        if source.kind == SourceKind::Immutable {
            return true;
        }
        if from > to {
            return false;
        }
        if let Some(b) = source.base {
            let base = &self.p.locals[b];
            if base.escapes() || base.writes().any(|w| w.statement > from && w.statement <= to) {
                return false;
            }
        }
        if let Some(name) = &source.parameter
            && self
                .p
                .name_occurrences(name)
                .iter()
                .any(|o| o.kind == Kind::Escape || (o.kind == Kind::Write && o.statement > from && o.statement <= to))
        {
            return false;
        }
        if source.kind == SourceKind::Local {
            return true;
        }
        for i in from + 1..=to {
            let node = &self.p.statements[i].node;
            if i == to
                && (is_receiver(node, read)
                    || (plain_move(node).is_some() && self.call_free(node))
                    || self.passed_by_value(node, read))
            {
                continue;
            }
            if !self.call_free(node) || !self.writes_only_private(node) {
                return false;
            }
        }
        true
    }

    fn chainable(source: &SyntaxNode) -> bool {
        source.kind() == K::PathExpr
            || (source.kind() == K::ConstructorExpr && matches!(first_word(source).as_str(), "NEW" | "CAST"))
    }

    fn valid(&self, v: &Variable<'_>, temp: &Temp, read: &Occurrence, placement: Placement) -> bool {
        let statement = read.statement;
        let node = &self.p.statements[statement].node;
        let kind = self.kind(&temp.source);
        if kind == ExpressionKind::Constant {
            let condition = matches!(
                node.kind(),
                K::IfStmt | K::ElseIfStmt | K::WhileStmt | K::CheckStmt | K::CaseStmt | K::WhenStmt
            );
            if !self.p.dominates(temp.write, statement)
                || (!temp.typed && condition && character_constant(&temp.source, self))
            {
                return false;
            }
        } else if self.p.next_executed(temp.write) != Some(statement)
            || !(self.p.statements[statement].simple || node.kind() == K::IfStmt)
        {
            return false;
        }
        if !self.type_matches(v, temp, node, placement) {
            return false;
        }
        if placement == Placement::Receiver && !Self::chainable(&temp.source) {
            return false;
        }
        let data = self.data_source(&temp.source);
        if kind == ExpressionKind::Constant {
            return true;
        }
        if data.as_ref().is_some_and(|d| d.kind == SourceKind::Local)
            && single_field(&temp.source).is_some()
            && placement == Placement::Move
        {
            // left for copy_chain
            return false;
        }
        if !self.not_written_in(&temp.source, statement) {
            return false;
        }
        if kind == ExpressionKind::Pure {
            return true;
        }
        if !self.evaluated_first(node, &read.token) || !self.always_evaluated(node, &read.token) {
            return false;
        }
        data.is_none_or(|d| self.unchanged_between(&d, temp.write, statement, &read.token))
    }

    /// `DATA(v) = <expression>.` with a single read.
    fn inline_temp(&self, v: &Variable<'_>) -> Option<Temp> {
        let declaration = &self.p.statements[v.declaration].node;
        let (target, op, source) = plain_move(declaration)?;
        if op != "="
            || target.kind() != K::InlineDecl
            || v.occurrences.len() != 1
            || v.occurrences[0].kind != Kind::Read
            || self.data_source(&source).is_some()
            || !self.target_independent(&source)
        {
            return None;
        }
        Some(Temp {
            write: v.declaration,
            source,
            remove: vec![v.declaration],
            typed: false,
        })
    }

    /// `DATA v TYPE t.`, `[CLEAR v.] v = <expression>.` with a single read
    /// after it.
    fn declared_temp(&self, v: &Variable<'_>) -> Option<Temp> {
        let declaration = &self.p.statements[v.declaration].node;
        if initial_declaration(self.p, v).is_none() || chained(declaration) || v.escapes() {
            return None;
        }
        let (clears, writes): (Vec<_>, Vec<_>) = v.writes().partition(|w| {
            let n = &self.p.statements[w.statement].node;
            plain_clear(n).is_some_and(|t| t == w.token) && !chained(n)
        });
        let reads: Vec<_> = v.reads().collect();
        let ([write], [read]) = (writes.as_slice(), reads.as_slice()) else { return None };
        let (target, op, source) = plain_move(&self.p.statements[write.statement].node)?;
        let single = tokens_of(&target);
        if op != "="
            || target.kind() != K::PathExpr
            || single.len() != 1
            || single[0] != write.token
            || clears.iter().any(|c| c.statement > write.statement)
            || read.statement <= write.statement
        {
            return None;
        }
        let mut remove = vec![v.declaration];
        remove.extend(clears.iter().map(|c| c.statement));
        remove.push(write.statement);
        Some(Temp {
            write: write.statement,
            source,
            remove,
            typed: true,
        })
    }
}

/// `+ - * / DIV MOD **` in a binary expression.
fn arithmetic(t: &SyntaxToken) -> bool {
    t.parent().is_some_and(|p| matches!(p.kind(), K::BinaryExpr | K::UnaryExpr))
        && matches!(
            t.text().to_ascii_uppercase().as_str(),
            "+" | "-" | "*" | "/" | "DIV" | "MOD" | "**"
        )
}

fn is_concatenation(node: &SyntaxNode) -> bool {
    node.kind() == K::BinaryExpr
        && node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
            .all(|t| t.text() == "&&")
}

/// One operand, operands joined by `&&`, `xsdbool( )`, or a constructor
/// expression with a type.
fn concatenation_only(source: &SyntaxNode) -> bool {
    match source.kind() {
        K::BinaryExpr => {
            is_concatenation(source)
                && source.children().all(|c| c.kind() != K::BinaryExpr || concatenation_only(&c))
                && source.children().all(|c| !matches!(c.kind(), K::ParenExpr | K::UnaryExpr))
        }
        K::UnaryExpr | K::ParenExpr => false,
        _ => true,
    }
}

fn literal_type(node: &SyntaxNode) -> Option<Type> {
    let tokens = tokens_of(node);
    let [t] = tokens.as_slice() else { return None };
    let text = t.text();
    match t.kind() {
        K::Number => text
            .parse::<i64>()
            .ok()
            .filter(|v| v.abs() <= 2_147_483_647)
            .map(|_| Type::Integer { bytes: 4 }),
        K::CharLiteral if text.len() >= 2 => {
            let len = text.chars().count() - 2 - text[1..text.len() - 1].matches("''").count();
            Some(Type::Char(len.max(1) as u32))
        }
        K::StringLiteral => Some(Type::String),
        _ => None,
    }
}

/// A character literal or character constant.
fn character_constant(source: &SyntaxNode, checker: &Checker<'_, '_, '_>) -> bool {
    let tokens = tokens_of(source);
    let [t] = tokens.as_slice() else { return false };
    match t.kind() {
        K::CharLiteral => true,
        K::Ident if source.kind() == K::PathExpr => {
            checker.immutable(t, None) && matches!(checker.ft.type_of(source), Type::Char(_))
        }
        _ => false,
    }
}

/// The token is the receiver of the method call chain of the statement:
/// `a->m( ).` or `x = a->m( ).`
fn is_receiver(node: &SyntaxNode, token: &SyntaxToken) -> bool {
    let chain = match node.kind() {
        K::CallStmt => node.children().find(|n| n.kind() == K::PathExpr),
        _ => plain_move(node).map(|m| m.2),
    };
    let Some(chain) = chain else { return false };
    if !chain.children().any(|n| n.kind() == K::ArgList) {
        return false;
    }
    let tokens: Vec<_> = chain.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    matches!(tokens.as_slice(), [NodeOrToken::Token(first), NodeOrToken::Token(arrow), ..] if first == token && arrow.text() == "->")
}

impl Rule for SingleUseExpressionTemp {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let info = cx.registry.info(cx.file.id);
        if info.symbols.decls.is_empty() || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, String, Fix)> = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                let checker = Checker { p: &p, ft, info };
                for v in &p.locals {
                    let temp = if v.inline { checker.inline_temp(v) } else { None }.or_else(|| checker.declared_temp(v));
                    let Some(read) = v.reads().next() else { continue };
                    let Some(temp) = temp else { continue };
                    let node = &p.statements[read.statement].node;
                    let Some(placement) = checker.placement(node, &read.token) else { continue };
                    if !checker.valid(v, &temp, read, placement) {
                        continue;
                    }
                    let source_text = temp.source.text().to_string().trim().to_string();
                    let mut edits = vec![TextEdit::replace(token_span(&read.token), source_text)];
                    for &s in &temp.remove {
                        edits.push(delete_statement(text, node_span(&p.statements[s].node)));
                    }
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    found.push((
                        node_span(&p.statements[temp.write].node),
                        format!("Use the expression directly instead of via {name}"),
                        Fix {
                            title: "Use the expression directly".to_string(),
                            edits,
                            safe: false,
                        },
                    ));
                }
            }
            found
        });
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(SingleUseExpressionTemp);
