//! Rules that are written in Rust instead of the grammar notation: names,
//! literals, expressions, conditions and the operand forms of Open SQL.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    /// A name: any word that is not an operator.
    Id,
    /// An integer literal.
    Int,
    /// A character, string or number literal, with an optional text symbol
    /// `'…'(001)`.
    Lit,
    /// An arithmetic, string or bit expression.
    Expr,
    /// A logical expression.
    Cond,
    /// One operand: a name with components, selectors, calls and table
    /// expressions, a literal, a template or a constructor expression.
    Operand,
    /// A writable operand or an inline declaration.
    Target,
    /// A type name: a word with components and selectors, or `#`.
    Type,
    /// A dynamic name `(name)` or `('NAME')`.
    Dyn,
    /// Any single token.
    Any,
    /// A parenthesized group `( … )` with any tokens inside, nested
    /// parentheses balanced.
    Balanced,
    /// A list position: `/`, `/10`, `10`, `pos`, each with an optional
    /// length `(20)`.
    Pos,
    /// A parameter list of a method call without parentheses (`CALL METHOD
    /// … EXPORTING …`, `RAISE EXCEPTION … EXPORTING …`).
    ParamGroups,
    /// Open SQL: a logical expression.
    SqlCond,
    /// Open SQL: an expression (field, host expression, aggregate, …).
    SqlExpr,
    /// Open SQL: a data source with joins.
    SqlSource,
}

impl Builtin {
    pub fn from_name(name: &str) -> Option<Builtin> {
        Some(match name {
            "id" => Builtin::Id,
            "int" => Builtin::Int,
            "lit" => Builtin::Lit,
            "expr" => Builtin::Expr,
            "cond" => Builtin::Cond,
            "operand" => Builtin::Operand,
            "target" => Builtin::Target,
            "type" => Builtin::Type,
            "dyn" => Builtin::Dyn,
            "any" => Builtin::Any,
            "balanced" => Builtin::Balanced,
            "pos" => Builtin::Pos,
            "param_groups" => Builtin::ParamGroups,
            "sql_cond" => Builtin::SqlCond,
            "sql_expr" => Builtin::SqlExpr,
            "sql_source" => Builtin::SqlSource,
            _ => return None,
        })
    }
}
