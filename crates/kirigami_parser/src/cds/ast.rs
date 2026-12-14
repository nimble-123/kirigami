//! A typed view of the CDS syntax tree for rules: definitions, annotations,
//! elements and associations.

use super::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use rowan::NodeOrToken;

/// A typed wrapper around a CDS syntax node.
pub trait AstNode: Sized {
    fn can_cast(kind: K) -> bool;
    fn cast(node: SyntaxNode) -> Option<Self>;
    fn syntax(&self) -> &SyntaxNode;
}

macro_rules! ast_node {
    ($(#[$m:meta])* $name:ident, $test:expr) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(SyntaxNode);

        impl AstNode for $name {
            fn can_cast(kind: K) -> bool {
                let test: fn(K) -> bool = $test;
                test(kind)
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
    /// The root of a CDS source.
    SourceFile,
    |k| k == K::SourceFile
);
ast_node!(
    /// A definition: `define view entity`, `define behavior for`, … .
    Definition,
    K::is_definition
);
ast_node!(
    /// `@Name.path: value`.
    Annotation,
    |k| k == K::Annotation
);
ast_node!(
    /// An element of a DDLS or DDLX block.
    Element,
    |k| k == K::Element
);
ast_node!(
    /// `association …` or `composition …`.
    Association,
    |k| k == K::AssociationDef
);
ast_node!(
    /// A statement of BDEF, SRVD or DCL.
    Stmt,
    |k| k == K::Stmt
);

fn tokens(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
}

fn child_text(node: &SyntaxNode, kind: K) -> Option<String> {
    node.children()
        .find(|n| n.kind() == kind)
        .map(|n| n.text().to_string())
}

/// The name after `as`/`alias` in an `Alias` child.
fn alias(node: &SyntaxNode) -> Option<String> {
    let a = node.children().find(|n| n.kind() == K::Alias)?;
    tokens(&a)
        .filter(|t| t.kind() == K::Ident)
        .last()
        .map(|t| t.text().to_string())
}

impl SourceFile {
    pub(crate) fn from_root(root: SyntaxNode) -> SourceFile {
        SourceFile(root)
    }

    /// The definitions of the source (usually one).
    pub fn definitions(&self) -> impl Iterator<Item = Definition> + use<> {
        self.0.children().filter_map(Definition::cast)
    }

    /// The annotations before the first definition (header annotations).
    pub fn annotations(&self) -> impl Iterator<Item = Annotation> + use<> {
        self.0.children().filter_map(Annotation::cast)
    }

    /// The statements outside a definition (BDEF: `managed …;`,
    /// `strict ( 2 );`).
    pub fn statements(&self) -> impl Iterator<Item = Stmt> + use<> {
        self.0.children().filter_map(Stmt::cast)
    }
}

impl Definition {
    pub fn kind(&self) -> K {
        self.0.kind()
    }

    /// The defined name.
    pub fn name(&self) -> Option<String> {
        child_text(&self.0, K::Name)
    }

    /// `alias` of a behavior definition.
    pub fn alias(&self) -> Option<String> {
        alias(&self.0)
    }

    /// Whether `root` is among the leading keywords.
    pub fn is_root(&self) -> bool {
        tokens(&self.0)
            .take_while(|t| t.kind() == K::Keyword)
            .any(|t| t.text().eq_ignore_ascii_case("root"))
    }

    /// The block of the definition.
    pub fn block(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() == K::Block)
    }

    /// The elements of the block (DDLS, DDLX).
    pub fn elements(&self) -> Vec<Element> {
        self.block()
            .map(|b| b.children().filter_map(Element::cast).collect())
            .unwrap_or_default()
    }

    /// The statements of the block (BDEF, SRVD, DCL).
    pub fn statements(&self) -> Vec<Stmt> {
        self.block()
            .map(|b| b.children().filter_map(Stmt::cast).collect())
            .unwrap_or_default()
    }

    /// Associations and compositions of the header and of the elements.
    pub fn associations(&self) -> impl Iterator<Item = Association> + use<> {
        self.0.descendants().filter_map(Association::cast)
    }

    /// The data source after `as select from` or `as projection on`.
    pub fn source(&self) -> Option<String> {
        let s = self
            .0
            .children()
            .find(|n| matches!(n.kind(), K::SelectSource | K::ProjectionSource))?;
        let ds = s.children().find(|n| n.kind() == K::DataSource)?;
        tokens(&ds).next().map(|t| t.text().to_string())
    }
}

impl Annotation {
    /// The dotted name without `@`: `EndUserText.label`.
    pub fn name(&self) -> String {
        self.0
            .children()
            .find(|n| n.kind() == K::AnnotationName)
            .map(|n| tokens(&n).map(|t| t.text().to_string()).collect::<String>())
            .unwrap_or_default()
    }

    /// The value node after `:`, if there is one.
    pub fn value(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() != K::AnnotationName)
    }

    /// Whether the annotation follows its element (`@<`).
    pub fn is_post(&self) -> bool {
        tokens(&self.0).next().is_some_and(|t| t.kind() == K::AtLt)
    }
}

impl Element {
    pub fn annotations(&self) -> impl Iterator<Item = Annotation> + use<> {
        self.0.children().filter_map(Annotation::cast)
    }

    /// Whether the element is a key element.
    pub fn is_key(&self) -> bool {
        tokens(&self.0).any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("key"))
    }

    /// The expression of the element (a path, a `case`, a `cast`, …).
    pub fn expression(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| {
            !matches!(
                n.kind(),
                K::Annotation
                    | K::Alias
                    | K::TypeRef
                    | K::RedirectedTo
                    | K::AssociationDef
                    | K::Error
            )
        })
    }

    /// The alias after `as`.
    pub fn alias(&self) -> Option<String> {
        alias(&self.0)
    }

    /// The name of the element in the result: the alias, else the last
    /// step of a path expression.
    pub fn name(&self) -> Option<String> {
        self.alias().or_else(|| {
            let e = self.expression()?;
            if e.kind() != K::PathExpr {
                return None;
            }
            tokens(&e)
                .filter(|t| matches!(t.kind(), K::Ident | K::DollarIdent))
                .last()
                .map(|t| t.text().to_string())
        })
    }

    /// The type after `:`, if given.
    pub fn type_ref(&self) -> Option<String> {
        let t = self.0.children().find(|n| n.kind() == K::TypeRef)?;
        let text = t.text().to_string();
        Some(text.trim_start_matches(':').trim().to_string())
    }
}

impl Association {
    /// `association` or `composition`.
    pub fn is_composition(&self) -> bool {
        tokens(&self.0)
            .next()
            .is_some_and(|t| t.text().eq_ignore_ascii_case("composition"))
    }

    /// The target entity.
    pub fn target(&self) -> Option<String> {
        let ds = self.0.children().find(|n| n.kind() == K::DataSource)?;
        tokens(&ds).next().map(|t| t.text().to_string())
    }

    /// The association name: the alias after `as`, else the element name
    /// for `_A : association to …`, else the target.
    pub fn name(&self) -> Option<String> {
        let ds = self.0.children().find(|n| n.kind() == K::DataSource);
        if let Some(a) = ds.as_ref().and_then(alias) {
            return Some(a);
        }
        if let Some(el) = self.0.parent().and_then(Element::cast) {
            return el.name();
        }
        self.target()
    }

    /// The cardinality as written (`[0..1]`, `of many to one`).
    pub fn cardinality(&self) -> Option<String> {
        child_text(&self.0, K::Cardinality).map(|s| s.trim().to_string())
    }

    /// The `on` condition.
    pub fn condition(&self) -> Option<SyntaxNode> {
        let on = self.0.children().find(|n| n.kind() == K::OnClause)?;
        on.children().next()
    }
}

impl Stmt {
    /// The words of the statement up to its first other token, in lower case
    /// and separated by one blank: `"create"`, `"draft action resume"`,
    /// `"field"` for `field ( readonly ) a;`.
    pub fn words(&self) -> String {
        let mut out = String::new();
        for t in tokens(&self.0) {
            if !matches!(t.kind(), K::Ident | K::Keyword) {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&t.text().to_ascii_lowercase());
        }
        out
    }

    /// The nested block, if the statement has one.
    pub fn block(&self) -> Option<SyntaxNode> {
        self.0.children().find(|n| n.kind() == K::Block)
    }

    /// The statements of the nested block.
    pub fn statements(&self) -> Vec<Stmt> {
        self.block()
            .map(|b| b.children().filter_map(Stmt::cast).collect())
            .unwrap_or_default()
    }

    /// The alias after `as` or `alias`.
    pub fn alias(&self) -> Option<String> {
        alias(&self.0)
    }
}
