//! Whether a data object of one type can be passed to a parameter of
//! another, as abaplint's `TypeUtils.isAssignableStrict` decides it for
//! variables (no literals, calculations or calls).

use kirigami_semantic::types::{TableKey, TableKind, TableType, Type};

fn deep_string(t: &Type) -> bool {
    match t {
        Type::Structure(s) => s
            .iter()
            .any(|c| matches!(c.ty, Type::String) || deep_string(&c.ty)),
        _ => false,
    }
}

fn open(t: &Type) -> bool {
    matches!(t, Type::Void(_) | Type::Any | Type::Data | Type::Unknown(_))
}

/// abaplint's `isCharLikeStrict`.
pub fn char_like_strict(t: &Type) -> bool {
    match t {
        Type::Structure(s) => s.iter().all(|c| char_like_strict(&c.ty)),
        Type::Table(tt) if tt.header_line => char_like_strict(&tt.row),
        Type::String
        | Type::Any
        | Type::Data
        | Type::Char(_)
        | Type::Simple
        | Type::CGeneric
        | Type::CLike
        | Type::Date
        | Type::CSequence
        | Type::NumericGeneric
        | Type::Numc(_)
        | Type::Time
        | Type::Unknown(_)
        | Type::Void(_) => true,
        _ => false,
    }
}

fn key_kind(k: &TableKey) -> u8 {
    match k {
        TableKey::Default => 0,
        TableKey::Empty => 1,
        TableKey::Components { .. } | TableKey::TableLine { .. } => 2,
    }
}

fn table_kind_compatible(s: &TableType, t: &TableType) -> bool {
    if matches!(s.kind, TableKind::Index | TableKind::Any) || s.header_line || t.header_line {
        return true;
    }
    match t.kind {
        TableKind::Any => true,
        TableKind::Index => s.kind != TableKind::Hashed,
        k => s.kind == k,
    }
}

/// The source can be passed where the target is expected.
pub fn assignable_strict(source: &Type, target: &Type) -> bool {
    if let Type::Structure(_) = target
        && !target.contains_void()
        && matches!(source, Type::Char(_) | Type::String | Type::Numc(_))
    {
        return false;
    }
    match target {
        Type::CLike => return char_like_strict(source),
        Type::CSequence
            if matches!(source, Type::Date | Type::Time | Type::Numc(_))
                || (matches!(source, Type::Structure(_)) && !source.contains_void()) =>
        {
            return false;
        }
        Type::PGeneric => {
            return matches!(source, Type::Packed { .. } | Type::PGeneric) || open(source);
        }
        _ => {}
    }
    match (source, target) {
        (Type::CGeneric, Type::String) => return false,
        (Type::Char(l), _) => match target {
            Type::Char(m) => return l == m,
            Type::Integer { .. } | Type::XString | Type::String => return false,
            Type::XSequence => return true,
            _ => {}
        },
        (Type::Hex(l), _) => match target {
            Type::Hex(m) => return l == m,
            Type::XString | Type::Integer { .. } | Type::Int8 => return false,
            _ => {}
        },
        (Type::Date | Type::Time | Type::Numc(_), Type::Char(_) | Type::String) => return false,
        (Type::String, _) => {
            return !(deep_string(target)
                || matches!(
                    target,
                    Type::Char(_)
                        | Type::Integer { .. }
                        | Type::CGeneric
                        | Type::GenericObjectRef
                        | Type::XSequence
                        | Type::XString
                        | Type::Table(_)
                        | Type::DataRef(_)
                        | Type::ObjectRef(_)
                ));
        }
        (Type::Structure(s), _) => {
            return match target {
                Type::Structure(t) => {
                    s.len() == t.len()
                        && s.iter()
                            .zip(t.iter())
                            .all(|(a, b)| assignable_strict(&a.ty, &b.ty))
                }
                Type::Simple | Type::CLike => char_like_strict(source),
                _ => open(target),
            };
        }
        (Type::Int8, Type::Integer { .. } | Type::String | Type::Float) => return false,
        (Type::Integer { .. }, _) => {
            if matches!(
                target,
                Type::String | Type::Date | Type::Char(_) | Type::Int8 | Type::Packed { .. }
            ) {
                return false;
            }
        }
        (
            Type::Packed {
                length: a,
                decimals: b,
            },
            Type::Packed {
                length: c,
                decimals: d,
            },
        ) => return a == c && b == d,
        (Type::Float, Type::Integer { .. }) => return false,
        (Type::XString, _) => {
            if matches!(
                target,
                Type::Char(_)
                    | Type::CLike
                    | Type::Integer { .. }
                    | Type::String
                    | Type::ObjectRef(_)
                    | Type::Hex(_)
            ) {
                return false;
            }
        }
        (Type::Table(s), _) => match target {
            Type::Table(t) => {
                if !table_kind_compatible(s, t) {
                    return false;
                }
                if matches!(s.row, Type::Any) || matches!(t.row, Type::Any) {
                    return true;
                }
                let (sk, tk) = (key_kind(&s.key), key_kind(&t.key));
                if sk != tk && sk != 2 && tk != 2 {
                    return false;
                }
                if sk == 1 && tk != 1 {
                    return false;
                }
                return assignable_strict(&s.row, &t.row);
            }
            t if open(t) => return true,
            _ => {}
        },
        _ => {}
    }
    assignable(source, target)
}

/// abaplint's `isAssignable`, where the strict check does not decide.
fn assignable(source: &Type, target: &Type) -> bool {
    match target {
        Type::Table(t) => {
            if t.header_line {
                return assignable(source, &t.row);
            }
            open(source) || matches!(source, Type::Table(_))
        }
        Type::ObjectRef(_) | Type::GenericObjectRef => {
            matches!(source, Type::ObjectRef(_) | Type::GenericObjectRef) || open(source)
        }
        Type::DataRef(_) => matches!(source, Type::DataRef(_)) || open(source),
        Type::Structure(_) => match source {
            Type::Table(s) if s.header_line => assignable(&s.row, target),
            s if open(s) => true,
            Type::Structure(_) => !(deep_string(target) && !deep_string(source)),
            _ if target.contains_void() => true,
            Type::String if deep_string(target) => false,
            _ => char_like_strict(target),
        },
        Type::Integer { .. } | Type::Char(_) | Type::String => match source {
            Type::Table(s) if !s.header_line => false,
            Type::Structure(_) => char_like_strict(source) && !deep_string(source),
            Type::ObjectRef(_) | Type::DataRef(_) | Type::GenericObjectRef => false,
            _ => true,
        },
        _ => true,
    }
}
