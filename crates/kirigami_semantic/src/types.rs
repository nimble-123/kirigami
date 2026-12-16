//! ABAP data types as the type analysis sees them.
//!
//! A type outside the project that kirigami cannot see (an SAP standard
//! object without dependency) is [`Type::Void`]; a type that should be in
//! the project but cannot be resolved is [`Type::Unknown`]. Rules treat
//! both as "nothing known".

use std::fmt;
use std::sync::Arc;

/// The kind of an internal table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TableKind {
    Standard,
    Sorted,
    Hashed,
    /// `ANY TABLE`, `INDEX TABLE` or a table without a kind.
    Any,
    Index,
}

/// The primary key of an internal table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TableKey {
    /// `WITH DEFAULT KEY` or none given.
    Default,
    /// `WITH EMPTY KEY`
    Empty,
    /// `WITH [UNIQUE|NON-UNIQUE] KEY …`, the components in upper case.
    Components { unique: bool, names: Vec<String> },
    /// The row itself (`table_line`).
    TableLine { unique: bool },
}

#[derive(Debug, Clone)]
pub struct TableType {
    pub row: Type,
    pub kind: TableKind,
    pub key: TableKey,
    /// Secondary keys, their names in upper case.
    pub secondary: Vec<String>,
    /// `WITH HEADER LINE`
    pub header_line: bool,
    /// A range table (`RANGE OF`, `SELECT-OPTIONS`).
    pub range: bool,
    /// The qualified name of the type it was declared with (`ZCL_X=>TY_TT`,
    /// `TY_TT`, a DDIC name), in upper case; not part of equality.
    pub name: Option<Arc<str>>,
}

impl PartialEq for TableType {
    fn eq(&self, other: &Self) -> bool {
        self.row == other.row
            && self.kind == other.kind
            && self.key == other.key
            && self.secondary == other.secondary
            && self.header_line == other.header_line
            && self.range == other.range
    }
}

impl Eq for TableType {}

impl std::hash::Hash for TableType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.row.hash(state);
        self.kind.hash(state);
        self.key.hash(state);
        self.secondary.hash(state);
        self.header_line.hash(state);
        self.range.hash(state);
    }
}

/// The components of a structure, with the qualified name of the type it
/// was declared with (not part of equality).
#[derive(Debug, Clone)]
pub struct StructureType {
    pub components: Vec<Component>,
    pub name: Option<Arc<str>>,
}

impl std::ops::Deref for StructureType {
    type Target = Vec<Component>;
    fn deref(&self) -> &Vec<Component> {
        &self.components
    }
}

impl PartialEq for StructureType {
    fn eq(&self, other: &Self) -> bool {
        self.components == other.components
    }
}

impl Eq for StructureType {}

impl std::hash::Hash for StructureType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.components.hash(state);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Component {
    /// In upper case.
    pub name: String,
    pub ty: Type,
}

/// A data type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    /// A type outside the project, by its name in upper case.
    Void(Arc<str>),
    /// A type that cannot be resolved, with the reason.
    Unknown(Arc<str>),
    // generic types
    Any,
    Data,
    Simple,
    CLike,
    CSequence,
    XSequence,
    NumericGeneric,
    DecFloatGeneric,
    /// `c` without length in a generic typing
    CGeneric,
    NGeneric,
    XGeneric,
    PGeneric,
    // elementary types
    Char(u32),
    Numc(u32),
    Hex(u32),
    String,
    XString,
    Date,
    Time,
    /// `i`, `b` (1 byte) and `s` (2 bytes)
    Integer {
        bytes: u8,
    },
    Int8,
    Float,
    Packed {
        length: u32,
        decimals: u32,
    },
    DecFloat16,
    DecFloat34,
    UtcLong,
    // complex types
    Structure(Arc<StructureType>),
    Table(Arc<TableType>),
    DataRef(Arc<Type>),
    /// A reference to a class or interface, the name in upper case.
    ObjectRef(Arc<str>),
    /// `REF TO object`
    GenericObjectRef,
    /// An enumerated type, its name in upper case.
    Enum(Arc<str>),
}

impl Type {
    pub fn void(name: &str) -> Type {
        Type::Void(Arc::from(name.to_ascii_uppercase()))
    }

    pub fn unknown(reason: impl Into<String>) -> Type {
        Type::Unknown(Arc::from(reason.into()))
    }

    pub fn structure(components: Vec<Component>) -> Type {
        Type::Structure(Arc::new(StructureType {
            components,
            name: None,
        }))
    }

    pub fn table(t: TableType) -> Type {
        Type::Table(Arc::new(t))
    }

    /// The qualified name of a structure or table type, in upper case.
    pub fn qualified_name(&self) -> Option<&str> {
        match self {
            Type::Structure(s) => s.name.as_deref(),
            Type::Table(t) => t.name.as_deref(),
            _ => None,
        }
    }

    /// The type with the qualified name set, if it is a structure or
    /// table.
    pub fn named(self, name: &str) -> Type {
        match &self {
            Type::Structure(s) => Type::Structure(Arc::new(StructureType {
                components: s.components.clone(),
                name: Some(Arc::from(name.to_ascii_uppercase())),
            })),
            Type::Table(t) => {
                let mut t = (**t).clone();
                t.name = Some(Arc::from(name.to_ascii_uppercase()));
                Type::Table(Arc::new(t))
            }
            _ => self,
        }
    }

    /// A standard table with default key of `row`.
    pub fn standard_table(row: Type) -> Type {
        Type::table(TableType {
            row,
            kind: TableKind::Standard,
            key: TableKey::Default,
            secondary: Vec::new(),
            header_line: false,
            range: false,
            name: None,
        })
    }

    pub fn data_ref(t: Type) -> Type {
        Type::DataRef(Arc::new(t))
    }

    pub fn object_ref(name: &str) -> Type {
        Type::ObjectRef(Arc::from(name.to_ascii_uppercase()))
    }

    pub fn is_void(&self) -> bool {
        matches!(self, Type::Void(_))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Type::Unknown(_))
    }

    /// Whether the type is generic, such as `any`, `c` without length or a
    /// table without row type or key.
    pub fn is_generic(&self) -> bool {
        match self {
            Type::Any
            | Type::Data
            | Type::Simple
            | Type::CLike
            | Type::CSequence
            | Type::XSequence
            | Type::NumericGeneric
            | Type::DecFloatGeneric
            | Type::CGeneric
            | Type::NGeneric
            | Type::XGeneric
            | Type::PGeneric => true,
            Type::Table(t) => {
                matches!(t.kind, TableKind::Any | TableKind::Index) || t.row.is_generic()
            }
            // `REF TO data` is a complete type, as in abaplint
            Type::DataRef(t) => {
                matches!(**t, Type::Any) || matches!(&**t, Type::Table(_) if t.is_generic())
            }
            _ => false,
        }
    }

    /// Whether the type is or contains a void type.
    pub fn contains_void(&self) -> bool {
        match self {
            Type::Void(_) => true,
            Type::Structure(c) => c.iter().any(|c| c.ty.contains_void()),
            Type::Table(t) => t.row.contains_void(),
            Type::DataRef(t) => t.contains_void(),
            _ => false,
        }
    }

    /// The first unknown type in the type, for messages.
    pub fn first_unknown(&self) -> Option<&str> {
        match self {
            Type::Unknown(r) => Some(r),
            Type::Structure(c) => c.iter().find_map(|c| c.ty.first_unknown()),
            Type::Table(t) => t.row.first_unknown(),
            Type::DataRef(t) => t.first_unknown(),
            _ => None,
        }
    }

    /// A component of a structure, by name in any case.
    pub fn component(&self, name: &str) -> Option<&Type> {
        match self {
            Type::Structure(c) => c
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map(|c| &c.ty),
            _ => None,
        }
    }

    /// The row type of a table.
    pub fn row(&self) -> Option<&Type> {
        match self {
            Type::Table(t) => Some(&t.row),
            _ => None,
        }
    }

    /// Whether values of the type are character-like (`c`, `n`, `d`, `t`,
    /// `string` and their generic forms).
    pub fn is_character_like(&self) -> bool {
        matches!(
            self,
            Type::Char(_)
                | Type::Numc(_)
                | Type::Date
                | Type::Time
                | Type::String
                | Type::CLike
                | Type::CSequence
                | Type::CGeneric
                | Type::NGeneric
        )
    }

    /// Whether the type is numeric (`i`, `int8`, `p`, `f`, `decfloat`).
    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            Type::Integer { .. }
                | Type::Int8
                | Type::Float
                | Type::Packed { .. }
                | Type::DecFloat16
                | Type::DecFloat34
                | Type::NumericGeneric
                | Type::DecFloatGeneric
                | Type::PGeneric
        )
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Void(n) => write!(f, "void ({n})"),
            Type::Unknown(r) => write!(f, "unknown ({r})"),
            Type::Any => f.write_str("any"),
            Type::Data => f.write_str("data"),
            Type::Simple => f.write_str("simple"),
            Type::CLike => f.write_str("clike"),
            Type::CSequence => f.write_str("csequence"),
            Type::XSequence => f.write_str("xsequence"),
            Type::NumericGeneric => f.write_str("numeric"),
            Type::DecFloatGeneric => f.write_str("decfloat"),
            Type::CGeneric => f.write_str("c"),
            Type::NGeneric => f.write_str("n"),
            Type::XGeneric => f.write_str("x"),
            Type::PGeneric => f.write_str("p"),
            Type::Char(l) => write!(f, "c LENGTH {l}"),
            Type::Numc(l) => write!(f, "n LENGTH {l}"),
            Type::Hex(l) => write!(f, "x LENGTH {l}"),
            Type::String => f.write_str("string"),
            Type::XString => f.write_str("xstring"),
            Type::Date => f.write_str("d"),
            Type::Time => f.write_str("t"),
            Type::Integer { bytes: 1 } => f.write_str("b"),
            Type::Integer { bytes: 2 } => f.write_str("s"),
            Type::Integer { .. } => f.write_str("i"),
            Type::Int8 => f.write_str("int8"),
            Type::Float => f.write_str("f"),
            Type::Packed { length, decimals } => write!(f, "p LENGTH {length} DECIMALS {decimals}"),
            Type::DecFloat16 => f.write_str("decfloat16"),
            Type::DecFloat34 => f.write_str("decfloat34"),
            Type::UtcLong => f.write_str("utclong"),
            Type::Structure(_) => f.write_str("structure"),
            Type::Table(t) => write!(f, "TABLE OF {}", t.row),
            Type::DataRef(t) => write!(f, "REF TO {t}"),
            Type::ObjectRef(n) => write!(f, "REF TO {n}"),
            Type::GenericObjectRef => f.write_str("REF TO object"),
            Type::Enum(n) => write!(f, "enum {n}"),
        }
    }
}

/// The built-in type `name` (upper case) with the length and decimals
/// given, `None` for a name that is no built-in type.
pub fn builtin(name: &str, length: Option<u32>, decimals: Option<u32>) -> Option<Type> {
    Some(match name {
        "STRING" => Type::String,
        "XSTRING" => Type::XString,
        "D" => Type::Date,
        "T" => Type::Time,
        "XSEQUENCE" => Type::XSequence,
        "CLIKE" => Type::CLike,
        "CSEQUENCE" => Type::CSequence,
        "DECFLOAT" => Type::DecFloatGeneric,
        "ANY" => Type::Any,
        "SIMPLE" => Type::Simple,
        "DATA" => Type::Data,
        "NUMERIC" => Type::NumericGeneric,
        "TABLE" | "ANY TABLE" => Type::table(TableType {
            row: Type::Any,
            kind: TableKind::Any,
            key: TableKey::Default,
            secondary: Vec::new(),
            header_line: false,
            range: false,
            name: None,
        }),
        "INDEX TABLE" => Type::table(TableType {
            row: Type::Any,
            kind: TableKind::Index,
            key: TableKey::Default,
            secondary: Vec::new(),
            header_line: false,
            range: false,
            name: None,
        }),
        "UTCLONG" => Type::UtcLong,
        "DECFLOAT16" => Type::DecFloat16,
        "DECFLOAT34" => Type::DecFloat34,
        "I" => Type::Integer { bytes: 4 },
        "B" => Type::Integer { bytes: 1 },
        "S" => Type::Integer { bytes: 2 },
        "INT8" => Type::Int8,
        "F" => Type::Float,
        "%_C_POINTER" => Type::Hex(8),
        "P" => match (length, decimals) {
            (None, None) => Type::PGeneric,
            (l, d) => Type::Packed {
                length: l.unwrap_or(8),
                decimals: d.unwrap_or(0),
            },
        },
        "C" => length.map_or(Type::CGeneric, Type::Char),
        "N" => length.map_or(Type::NGeneric, Type::Numc),
        "X" => length.map_or(Type::XGeneric, Type::Hex),
        _ => return None,
    })
}

/// The built-in type `name` (upper case) of a declaration: `c`, `n`, `x`
/// and `p` without length have their default length there.
pub fn builtin_declared(name: &str, length: Option<u32>, decimals: Option<u32>) -> Option<Type> {
    match name {
        "C" => Some(Type::Char(length.unwrap_or(1))),
        "N" => Some(Type::Numc(length.unwrap_or(1))),
        "X" => Some(Type::Hex(length.unwrap_or(1))),
        "P" => Some(Type::Packed {
            length: length.unwrap_or(8),
            decimals: decimals.unwrap_or(0),
        }),
        _ => builtin(name, length, decimals),
    }
}
