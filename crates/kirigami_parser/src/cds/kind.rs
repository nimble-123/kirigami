//! Kinds of the CDS syntax tree: tokens, structure, annotations,
//! definitions, clauses and expressions.

use rowan::Language;

macro_rules! kinds {
    (
        tokens { $($(#[$tok_m:meta])* $tok:ident,)* }
        nodes { $($(#[$node_m:meta])* $node:ident,)* }
        definitions { $($(#[$def_m:meta])* $def:ident,)* }
    ) => {
        /// The kind of a token or node in the CDS syntax tree.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        pub enum SyntaxKind {
            $($(#[$tok_m])* $tok,)* $($(#[$node_m])* $node,)* $($(#[$def_m])* $def,)*
        }

        impl SyntaxKind {
            /// All kinds, in the order of their raw values.
            pub const ALL: &'static [SyntaxKind] = &[
                $(SyntaxKind::$tok,)* $(SyntaxKind::$node,)* $(SyntaxKind::$def,)*
            ];
            const TOKENS: &'static [SyntaxKind] = &[$(SyntaxKind::$tok,)*];
            const DEFINITIONS: &'static [SyntaxKind] = &[$(SyntaxKind::$def,)*];
        }
    };
}

kinds! {
    tokens {
        Whitespace,
        Newline,
        /// `//` comment, or `--` in DDLS, DDLX and DCL.
        LineComment,
        /// `/* … */` comment.
        BlockComment,
        Ident,
        /// `$projection`, `$parameters`, `$session`, …
        DollarIdent,
        /// `#VALUE`.
        EnumValue,
        String,
        Number,
        At,
        /// `@<`.
        AtLt,
        LBrace,
        RBrace,
        LParen,
        RParen,
        LBracket,
        RBracket,
        Semicolon,
        Comma,
        Dot,
        Colon,
        /// An operator character: `= < > ! + - * /` and so on.
        Punct,
        /// A word the parser read as a keyword.
        Keyword,
    }
    nodes {
        SourceFile,
        /// Tokens the parser could not place.
        Error,
        /// `{ … }` with the elements or statements of a definition.
        Block,
        /// A bracketed group of tokens the parser keeps without structure.
        Group,
        /// A statement of a BDEF, SRVD or DCL source, or an item in its
        /// block, up to its `;` or its block.
        Stmt,
        /// An element of a block: a field, association or annotation target.
        Element,
        /// `@Name.path: value` or `@<…` after an element.
        Annotation,
        /// The dotted name of an annotation or annotation property.
        AnnotationName,
        /// `[ … ]` as an annotation value.
        AnnotationArray,
        /// `{ … }` as an annotation value.
        AnnotationObject,
        /// `name: value` in an annotation object.
        AnnotationProperty,
        /// The name of a definition.
        Name,
        /// `with parameters p : type, …`.
        ParamList,
        Param,
        /// `as select [distinct] from <source>`.
        SelectSource,
        /// `as projection on <source>`.
        ProjectionSource,
        /// A data source with optional parameter binding and alias.
        DataSource,
        /// `[inner|left outer|…] join <source> on <condition>`.
        JoinClause,
        /// `association …`, `composition …` with target, alias and condition.
        AssociationDef,
        /// `[0..1]`, `[*]`, `of many to one`, …
        Cardinality,
        /// `as <alias>`.
        Alias,
        /// `: <type>` of an element or parameter.
        TypeRef,
        /// `: redirected to [composition child | parent] <entity>`.
        RedirectedTo,
        WhereClause,
        GroupByClause,
        HavingClause,
        /// `union [all]`, `except`, `intersect` with the next select.
        UnionClause,
        /// `on <condition>` of a join or association.
        OnClause,
        /// `with default filter <condition>`.
        DefaultFilter,
        /// A path `a.b._c[filter].d`, `$projection.x`.
        PathExpr,
        /// `[ … ]` after a path step.
        PathFilter,
        /// `:param`.
        ParamRef,
        Literal,
        /// `name( args )`.
        CallExpr,
        ArgList,
        /// `name : value` or `name => value` in an argument list.
        NamedArg,
        CaseExpr,
        WhenClause,
        ElseClause,
        /// `cast( <expr> as <type> [preserving type] )`.
        CastExpr,
        /// `+ - * /`.
        BinaryExpr,
        /// `-x`.
        UnaryExpr,
        ParenExpr,
        /// `=`, `<>`, `is null`, `between`, `like`, …
        ComparisonExpr,
        /// `and`, `or`.
        LogicalExpr,
        NotExpr,
        /// `inheriting conditions from entity … [replacing { … }]` (DCL).
        InheritExpr,
    }
    definitions {
        /// `define [root] view entity … as select from | as projection on`.
        ViewEntityDef,
        /// `define view … as select from` (with `@AbapCatalog.sqlViewName`).
        ViewDef,
        CustomEntityDef,
        AbstractEntityDef,
        TableFunctionDef,
        HierarchyDef,
        /// `extend view [entity] | extend custom entity | …`.
        ExtendDef,
        /// `annotate entity | annotate view` (DDLX).
        AnnotateDef,
        /// `define role` (DCL).
        RoleDef,
        /// `define behavior for` (BDEF).
        BehaviorDef,
        /// `define service` (SRVD).
        ServiceDef,
        /// Another `define …`.
        OtherDef,
    }
}

impl SyntaxKind {
    /// The kind with the raw value `raw`, if there is one.
    pub fn from_raw(raw: u16) -> Option<SyntaxKind> {
        SyntaxKind::ALL.get(raw as usize).copied()
    }

    pub fn is_token(self) -> bool {
        self <= *SyntaxKind::TOKENS.last().unwrap_or(&SyntaxKind::Keyword)
    }

    /// Whitespace, line breaks and comments.
    pub fn is_trivia(self) -> bool {
        self <= SyntaxKind::BlockComment
    }

    pub fn is_comment(self) -> bool {
        matches!(self, SyntaxKind::LineComment | SyntaxKind::BlockComment)
    }

    /// A definition node such as [`SyntaxKind::ViewEntityDef`].
    pub fn is_definition(self) -> bool {
        SyntaxKind::DEFINITIONS.contains(&self)
    }
}

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> rowan::SyntaxKind {
        rowan::SyntaxKind(kind as u16)
    }
}

/// The CDS family for [`rowan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cds {}

impl Language for Cds {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        SyntaxKind::from_raw(raw.0).unwrap_or(SyntaxKind::Error)
    }

    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<Cds>;
pub type SyntaxToken = rowan::SyntaxToken<Cds>;
pub type SyntaxElement = rowan::SyntaxElement<Cds>;

#[cfg(test)]
mod tests {
    use super::SyntaxKind;
    use abap_syntax::cds::TokenKind as L;

    /// The token kinds of the tree have the raw values of the lexer kinds.
    #[test]
    fn token_kinds_match_the_lexer() {
        assert_eq!(SyntaxKind::Punct as u16, L::Punct as u16);
        assert_eq!(SyntaxKind::Ident as u16, L::Ident as u16);
        assert_eq!(SyntaxKind::BlockComment as u16, L::BlockComment as u16);
    }
}
