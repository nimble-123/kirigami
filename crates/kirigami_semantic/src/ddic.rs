//! The dictionary: domains, data elements, tables, table types and views
//! as their abapGit metadata describes them, and their types.

use crate::registry::Registry;
use crate::types::{Component, TableKey, TableKind, TableType, Type};
use crate::xml::{self, Element};

/// A field of a table or structure (`DD03P`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TableField {
    pub fieldname: String,
    pub rollname: String,
    pub comptype: String,
    pub reftype: String,
    pub datatype: String,
    pub leng: String,
    pub decimals: String,
    pub precfield: String,
    pub groupname: String,
    /// `KEYFLAG` is `X`.
    pub keyflag: bool,
}

/// A field of a view (`DD27P`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ViewField {
    pub viewfield: String,
    pub tabname: String,
    pub fieldname: String,
    pub datatype: String,
    pub leng: String,
    pub decimals: String,
}

/// What the metadata of a dictionary object defines.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DdicDef {
    Domain {
        datatype: String,
        leng: String,
        decimals: String,
    },
    DataElement {
        refkind: String,
        domname: String,
        datatype: String,
        leng: String,
        decimals: String,
    },
    Table {
        /// `TABCLASS`: `TRANSP`, `INTTAB`, `APPEND`, …
        tabclass: String,
        /// `SQLTAB`: the table an append structure extends.
        sqltab: String,
        fields: Vec<TableField>,
    },
    TableType {
        rowtype: String,
        rowkind: String,
        datatype: String,
        leng: String,
        decimals: String,
        accessmode: String,
        keykind: String,
        keydef: String,
        keys: Vec<String>,
    },
    View {
        external: bool,
        fields: Vec<ViewField>,
    },
}

fn val(e: &Element, name: &str) -> String {
    e.value(name).unwrap_or("").trim().to_string()
}

/// The upper-case value: names in the metadata are upper case, but be
/// safe.
fn name(e: &Element, n: &str) -> String {
    val(e, n).to_ascii_uppercase()
}

impl DdicDef {
    /// Reads the definition from abapGit metadata, `None` for other
    /// metadata.
    pub fn parse(text: &str) -> Option<DdicDef> {
        if !["<DD01V>", "<DD04V>", "<DD02V>", "<DD40V>", "<DD25V>"]
            .iter()
            .any(|t| text.contains(t))
        {
            return None;
        }
        let doc = xml::parse(text).ok()?;
        let values = doc.at(&["asx:abap", "asx:values"])?;
        if let Some(d) = values.child("DD01V") {
            return Some(DdicDef::Domain {
                datatype: name(d, "DATATYPE"),
                leng: val(d, "LENG"),
                decimals: val(d, "DECIMALS"),
            });
        }
        if let Some(d) = values.child("DD04V") {
            return Some(DdicDef::DataElement {
                refkind: name(d, "REFKIND"),
                domname: name(d, "DOMNAME"),
                datatype: name(d, "DATATYPE"),
                leng: val(d, "LENG"),
                decimals: val(d, "DECIMALS"),
            });
        }
        if let Some(head) = values.child("DD02V") {
            let fields = values
                .child("DD03P_TABLE")
                .map(|t| {
                    t.all("DD03P")
                        .map(|f| TableField {
                            fieldname: name(f, "FIELDNAME"),
                            rollname: name(f, "ROLLNAME"),
                            comptype: name(f, "COMPTYPE"),
                            reftype: name(f, "REFTYPE"),
                            datatype: name(f, "DATATYPE"),
                            leng: val(f, "LENG"),
                            decimals: val(f, "DECIMALS"),
                            precfield: name(f, "PRECFIELD"),
                            groupname: name(f, "GROUPNAME"),
                            keyflag: name(f, "KEYFLAG") == "X",
                        })
                        .collect()
                })
                .unwrap_or_default();
            return Some(DdicDef::Table {
                tabclass: name(head, "TABCLASS"),
                sqltab: name(head, "SQLTAB"),
                fields,
            });
        }
        if let Some(d) = values.child("DD40V") {
            let keys = values
                .child("DD42V")
                .map(|k| k.all("DD42V").map(|f| name(f, "KEYFIELD")).collect())
                .unwrap_or_default();
            return Some(DdicDef::TableType {
                rowtype: name(d, "ROWTYPE"),
                rowkind: name(d, "ROWKIND"),
                datatype: name(d, "DATATYPE"),
                leng: val(d, "LENG"),
                decimals: val(d, "DECIMALS"),
                accessmode: name(d, "ACCESSMODE"),
                keykind: name(d, "KEYKIND"),
                keydef: name(d, "KEYDEF"),
                keys,
            });
        }
        if let Some(h) = values.child("DD25V") {
            let fields = values
                .child("DD27P_TABLE")
                .map(|t| {
                    t.all("DD27P")
                        .map(|f| ViewField {
                            viewfield: name(f, "VIEWFIELD"),
                            tabname: name(f, "TABNAME"),
                            fieldname: name(f, "FIELDNAME"),
                            datatype: name(f, "EXVDATATYPE"),
                            leng: val(f, "EXVFLENGTH"),
                            decimals: val(f, "EXVDECIMALS"),
                        })
                        .collect()
                })
                .unwrap_or_default();
            return Some(DdicDef::View {
                external: val(h, "VIEWCLASS") == "X",
                fields,
            });
        }
        None
    }
}

fn number(s: &str) -> Option<u32> {
    s.trim().parse().ok()
}

/// Resolves dictionary types of a registry. Names outside the error
/// namespace that are not found are void, others unknown.
pub struct Ddic<'r> {
    pub registry: &'r Registry,
    in_error_namespace: Box<dyn Fn(&str) -> bool + 'r>,
}

const MAX_DEPTH: usize = 24;

impl<'r> Ddic<'r> {
    pub fn new(registry: &'r Registry, in_error_namespace: impl Fn(&str) -> bool + 'r) -> Ddic<'r> {
        Ddic {
            registry,
            in_error_namespace: Box::new(in_error_namespace),
        }
    }

    pub fn in_error_namespace(&self, name: &str) -> bool {
        (self.in_error_namespace)(name)
    }

    /// The definition of an object of the type, by name.
    pub fn definition(&self, object_type: &str, name: &str) -> Option<&'r DdicDef> {
        let id = self.registry.find(object_type, name)?;
        self.registry
            .files_of(id)
            .find_map(|(_, i)| i.ddic.as_ref())
    }

    fn missing(&self, name: &str, how: &str) -> Type {
        if self.in_error_namespace(name) {
            Type::unknown(format!("{name} not found, {how}"))
        } else {
            Type::void(name)
        }
    }

    /// The predefined dictionary type `text` (`CHAR`, `DEC`, …).
    pub fn text_to_type(text: &str, length: &str, decimals: &str, info: &str) -> Type {
        let len = number(length);
        match text {
            "DEC" | "D16F" | "D34F" | "CURR" | "QUAN" => match len {
                None => Type::unknown(format!("{text} unknown length, {info}")),
                Some(l) => Type::Packed {
                    length: (l + 1).div_ceil(2),
                    decimals: number(decimals).unwrap_or(0),
                },
            },
            "ACCP" => Type::Numc(6),
            "LANG" => Type::Char(1),
            "CLNT" => Type::Char(3),
            "CUKY" => Type::Char(5),
            "UNIT" => Type::Char(3),
            "UTCL" | "UTCLONG" => Type::UtcLong,
            "NUMC" => len.map_or_else(
                || Type::unknown(format!("{text} unknown length")),
                Type::Numc,
            ),
            "CHAR" | "LCHR" => len.map_or_else(
                || Type::unknown(format!("{text} unknown length")),
                Type::Char,
            ),
            "RAW" | "LRAW" => len.map_or_else(
                || Type::unknown(format!("{text} unknown length")),
                Type::Hex,
            ),
            "TIMN" | "TIMS" => Type::Time,
            "DECFLOAT16" | "D16N" | "D16R" | "DF16_RAW" | "D16D" | "DF16_DEC" => Type::DecFloat16,
            "DECFLOAT34" | "D34N" | "D34R" | "DF34_RAW" | "D34D" | "DF34_DEC" => Type::DecFloat34,
            "FLTP" => Type::Float,
            "DATN" | "DATS" => Type::Date,
            "INT1" => Type::Integer { bytes: 1 },
            "INT2" => Type::Integer { bytes: 2 },
            "INT4" => Type::Integer { bytes: 4 },
            "INT8" => Type::Int8,
            "SSTR" | "SSTRING" | "STRG" | "STRING" => Type::String,
            "RSTR" | "RAWSTRING" | "GEOM_EWKB" => Type::XString,
            "D16S" | "D34S" | "DF16_SCL" | "DF34_SCL" | "PREC" | "VARC" => {
                Type::unknown(format!("{text} is an obsolete data type"))
            }
            _ => Type::unknown(format!("{text} unknown basic ddic type")),
        }
    }

    /// A class or interface reference, void or unknown otherwise.
    /// The key fields of a database table of the project, includes
    /// expanded, as abaplint's listKeys.
    pub fn table_keys(&self, name: &str) -> Option<Vec<String>> {
        let Some(DdicDef::Table { fields, .. }) = self.definition("TABL", name) else {
            return None;
        };
        let mut out = Vec::new();
        for f in fields.iter().filter(|f| f.keyflag) {
            let include = f.fieldname == ".INCLUDE" || f.fieldname.starts_with(".INCLU-");
            if include {
                let suffix = if f.fieldname.starts_with(".INCLU-") && f.fieldname != ".INCLU--AP" {
                    &f.fieldname[".INCLU-".len()..]
                } else {
                    ""
                };
                if let Type::Structure(c) = self.lookup_table_or_view(&f.precfield) {
                    out.extend(c.iter().map(|c| format!("{}{suffix}", c.name)));
                }
            } else {
                out.push(f.fieldname.clone());
            }
        }
        Some(out)
    }

    /// The client field of a database table: its first key field, if that
    /// has type `CLNT` (or is named `MANDT` or `CLIENT`).
    pub fn client_field(&self, name: &str) -> Option<String> {
        let first = self.table_keys(name)?.into_iter().next()?;
        let Some(DdicDef::Table { fields, .. }) = self.definition("TABL", name) else {
            return None;
        };
        let field = fields
            .iter()
            .find(|f| f.fieldname.eq_ignore_ascii_case(&first));
        let clnt =
            field.is_some_and(|f| f.datatype == "CLNT" || f.rollname.eq_ignore_ascii_case("MANDT"));
        (clnt || matches!(first.to_ascii_uppercase().as_str(), "MANDT" | "CLIENT")).then_some(first)
    }

    pub fn lookup_object(&self, name: &str) -> Type {
        if self.registry.find("CLAS", name).is_some() || self.registry.find("INTF", name).is_some()
        {
            Type::object_ref(name)
        } else if self.in_error_namespace(name) {
            Type::unknown(name)
        } else {
            Type::void(name)
        }
    }

    /// A table, view, table type or data element of the name, `None` if
    /// there is none.
    pub fn lookup_no_void(&self, name: &str) -> Option<Type> {
        self.lookup_no_void_at(name, 0)
    }

    fn lookup_no_void_at(&self, name: &str, depth: usize) -> Option<Type> {
        for t in ["TABL", "VIEW", "TTYP", "DTEL"] {
            if self.registry.find(t, name).is_some() {
                return Some(self.object_type(t, name, depth));
            }
        }
        None
    }

    /// Any dictionary type of the name.
    pub fn lookup(&self, name: &str) -> Type {
        self.lookup_at(name, 0)
    }

    fn lookup_at(&self, name: &str, depth: usize) -> Type {
        self.lookup_no_void_at(name, depth)
            .unwrap_or_else(|| self.missing(name, "lookup"))
    }

    pub fn lookup_data_element(&self, name: &str) -> Type {
        self.typed("DTEL", name, "lookupDataElement", 0)
    }

    pub fn lookup_table_or_view(&self, name: &str) -> Type {
        self.table_or_view(name, 0)
    }

    pub fn lookup_table_type(&self, name: &str) -> Type {
        self.typed("TTYP", name, "lookupTableType", 0)
    }

    fn table_or_view(&self, name: &str, depth: usize) -> Type {
        if self.registry.find("TABL", name).is_some() {
            return self.object_type("TABL", name, depth);
        }
        if self.registry.find("VIEW", name).is_some() {
            return self.object_type("VIEW", name, depth);
        }
        self.missing(name, "lookupView")
    }

    fn typed(&self, object_type: &str, name: &str, how: &str, depth: usize) -> Type {
        if self.registry.find(object_type, name).is_some() {
            self.object_type(object_type, name, depth)
        } else {
            self.missing(name, how)
        }
    }

    /// The type of the dictionary object.
    pub fn object_type(&self, object_type: &str, name: &str, depth: usize) -> Type {
        if depth > MAX_DEPTH {
            return Type::unknown(format!("{name}, too deep"));
        }
        let Some(def) = self.definition(object_type, name) else {
            return Type::unknown(format!("{name}, parser error"));
        };
        let depth = depth + 1;
        match def {
            DdicDef::Domain {
                datatype,
                leng,
                decimals,
            } => Ddic::text_to_type(datatype, leng, decimals, name),
            DdicDef::DataElement {
                refkind,
                domname,
                datatype,
                leng,
                decimals,
            } => match refkind.as_str() {
                "D" => {
                    if domname.is_empty() {
                        return Type::unknown(format!("DOMNAME unexpectely empty in {name}"));
                    }
                    if self.registry.find("DOMA", domname).is_some() {
                        self.object_type("DOMA", domname, depth)
                    } else if self.in_error_namespace(domname) {
                        Type::unknown(format!("{domname}, lookupDomain"))
                    } else {
                        Type::void(domname)
                    }
                }
                "R" => {
                    if domname.is_empty() {
                        return Type::unknown(format!("DOMNAME unexpectely empty in {name}"));
                    }
                    self.lookup_object(domname)
                }
                _ => {
                    if datatype.is_empty() {
                        return Type::unknown(format!("DATATYPE unexpectely empty in {name}"));
                    }
                    Ddic::text_to_type(datatype, leng, decimals, name)
                }
            },
            DdicDef::TableType {
                rowtype,
                rowkind,
                datatype,
                leng,
                decimals,
                accessmode,
                keykind,
                keydef,
                keys,
            } => {
                let row = match rowkind.as_str() {
                    "S" => self.table_or_view(rowtype, depth),
                    "E" => self.typed("DTEL", rowtype, "lookupDataElement", depth),
                    "L" => self.typed("TTYP", rowtype, "lookupTableType", depth),
                    "R" if rowtype == "OBJECT" => Type::GenericObjectRef,
                    "R" if rowtype == "DATA" => Type::data_ref(Type::Data),
                    "R" => self.lookup_object(rowtype),
                    "" if !rowtype.is_empty() => self.lookup_at(rowtype, depth),
                    "" => {
                        if datatype.is_empty() {
                            return Type::unknown(format!("Table Type, empty DATATYPE{name}"));
                        }
                        Ddic::text_to_type(datatype, leng, decimals, name)
                    }
                    other => {
                        return Type::unknown(format!(
                            "Table Type, unknown kind \"{other}\"{name}"
                        ));
                    }
                };
                let kind = match accessmode.as_str() {
                    "S" => TableKind::Sorted,
                    "H" => TableKind::Hashed,
                    "I" => TableKind::Index,
                    "A" => TableKind::Any,
                    _ => TableKind::Standard,
                };
                let unique = keykind == "U";
                let key = match keydef.as_str() {
                    "T" => TableKey::TableLine { unique },
                    "K" if !keys.is_empty() => TableKey::Components {
                        unique,
                        names: keys.clone(),
                    },
                    "E" => TableKey::Empty,
                    _ => TableKey::Default,
                };
                Type::table(TableType {
                    row,
                    kind,
                    key,
                    secondary: Vec::new(),
                    header_line: false,
                    range: false,
                    name: None,
                })
            }
            DdicDef::Table { fields, .. } => self.table(name, fields, depth),
            DdicDef::View { external, fields } => {
                let mut components = Vec::new();
                for f in fields {
                    if f.viewfield == "*" || f.viewfield == "-" {
                        continue;
                    }
                    if *external {
                        let ty = if f.datatype.is_empty() {
                            Type::void("ExternalView")
                        } else {
                            Ddic::text_to_type(&f.datatype, &f.leng, &f.decimals, name)
                        };
                        components.push(Component {
                            name: f.viewfield.clone(),
                            ty,
                        });
                        continue;
                    }
                    if f.tabname == name {
                        return Type::unknown(format!("Unexpected self reference in view {name}"));
                    }
                    let found = self.table_or_view(&f.tabname, depth);
                    if f.viewfield == ".APPEND" {
                        continue;
                    }
                    let ty = match &found {
                        Type::Structure(_) => {
                            found.component(&f.fieldname).cloned().unwrap_or_else(|| {
                                Type::unknown(format!(
                                    "{} not found in {}, VIEW parse type",
                                    f.fieldname, f.tabname
                                ))
                            })
                        }
                        _ => found,
                    };
                    components.push(Component {
                        name: f.viewfield.clone(),
                        ty,
                    });
                }
                if components.is_empty() {
                    return Type::unknown(format!("View {name} does not contain any components"));
                }
                Type::structure(components)
            }
        }
    }

    fn table(&self, name: &str, fields: &[TableField], depth: usize) -> Type {
        let mut components: Vec<Component> = Vec::new();
        let mut failed: Option<Type> = None;
        for f in fields {
            let push = |components: &mut Vec<Component>, ty: Type| {
                components.push(Component {
                    name: f.fieldname.clone(),
                    ty,
                })
            };
            match f.comptype.as_str() {
                "E" => {
                    let ty = self.typed("DTEL", &f.rollname, "lookupDataElement", depth);
                    push(&mut components, ty);
                }
                _ if f.fieldname == ".INCLUDE" || f.fieldname.starts_with(".INCLU-") => {
                    if f.precfield.is_empty() {
                        failed.get_or_insert_with(|| {
                            Type::unknown(format!(
                                "Table, parser error, PRECFIELD undefined, {name}"
                            ))
                        });
                        continue;
                    }
                    let found = self.table_or_view(&f.precfield, depth);
                    match &found {
                        Type::Structure(c) => {
                            if !f.groupname.is_empty() {
                                components.push(Component {
                                    name: f.groupname.clone(),
                                    ty: found.clone(),
                                });
                            }
                            let postfix = if f.fieldname.starts_with(".INCLU-")
                                && f.fieldname != ".INCLU--AP"
                            {
                                &f.fieldname[".INCLU-".len()..]
                            } else {
                                ""
                            };
                            for c in c.iter() {
                                components.push(Component {
                                    name: format!("{}{postfix}", c.name),
                                    ty: c.ty.clone(),
                                });
                            }
                        }
                        Type::Unknown(_)
                            if f.precfield.starts_with("CI_") || f.precfield.starts_with("SI_") => {
                        }
                        Type::Unknown(_) | Type::Void(_) => {
                            failed.get_or_insert(found);
                        }
                        _ => push(&mut components, found),
                    }
                }
                "S" => {
                    let ty = self.table_or_view(&f.rollname, depth);
                    push(&mut components, ty);
                }
                "R" => {
                    let ty = match (f.rollname.as_str(), f.reftype.as_str()) {
                        ("DATA", _) => Type::data_ref(Type::Any),
                        ("OBJECT", _) => Type::GenericObjectRef,
                        (r, "S") => Type::data_ref(self.table_or_view(r, depth)),
                        (r, "L") => Type::data_ref(self.typed("TTYP", r, "lookupTableType", depth)),
                        (r, "E") => {
                            Type::data_ref(self.typed("DTEL", r, "lookupDataElement", depth))
                        }
                        (r, _) => self.lookup_object(r),
                    };
                    push(&mut components, ty);
                }
                "L" => {
                    let ty = self.typed("TTYP", &f.rollname, "lookupTableType", depth);
                    push(&mut components, ty);
                }
                "" => {
                    let info = format!("{name}-{}", f.fieldname);
                    push(
                        &mut components,
                        Ddic::text_to_type(&f.datatype, &f.leng, &f.decimals, &info),
                    );
                }
                other => push(
                    &mut components,
                    Type::unknown(format!("Table {name}, unknown component type \"{other}\"")),
                ),
            }
        }
        if let Some(f) = failed {
            return f;
        }
        if components.is_empty() {
            return Type::unknown(format!(
                "Table/Structure {name} does not contain any components"
            ));
        }
        Type::structure(components)
    }
}
