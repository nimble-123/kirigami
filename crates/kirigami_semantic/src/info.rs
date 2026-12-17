//! What an ABAP file declares: class definitions and implementations and
//! interfaces, with their methods, implemented interfaces and aliases.

use abap_syntax::Span;
use kirigami_parser::abap::ast::{AstNode, Block, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;

/// A name as written, with where it is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

impl Ident {
    fn of_token(t: &SyntaxToken) -> Ident {
        Ident {
            name: t.text().to_string(),
            span: span_of(t.text_range()),
        }
    }

    fn of_node(n: &SyntaxNode) -> Ident {
        // trivia and pragmas the parser attaches to the name are no part
        // of it (`METHOD run ##NEEDED.`)
        let tokens: Vec<_> = n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia() && t.kind() != K::Pragma)
            .collect();
        let range = match (tokens.first(), tokens.last()) {
            (Some(a), Some(b)) => a.text_range().cover(b.text_range()),
            _ => kirigami_parser::abap::ast::trimmed_range(n),
        };
        Ident {
            name: tokens.iter().map(|t| t.text()).collect(),
            span: span_of(range),
        }
    }

    /// Whether the name equals `other`, ignoring case.
    pub fn is(&self, other: &str) -> bool {
        self.name.eq_ignore_ascii_case(other)
    }
}

/// One `CONSTANTS` statement of a class definition, also inside
/// `BEGIN OF … END OF`, the way abaplint lists them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Constant {
    pub name: Ident,
    /// The first token of the first type name, empty without one.
    pub type_name: String,
    /// The token after `VALUE` without its first and last character
    /// (`'A'` gives `A`); empty without `VALUE`.
    pub value: String,
    pub visibility: Visibility,
}

/// `METHODS` or `CLASS-METHODS` in a class or interface definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodDef {
    pub name: Ident,
    pub is_abstract: bool,
    /// `CLASS-METHODS`
    pub is_static: bool,
    pub redefinition: bool,
    pub default_ignore: bool,
    pub default_fail: bool,
    /// `FOR TESTING`
    pub for_testing: bool,
    /// The section; in interfaces always public.
    pub visibility: Visibility,
    /// `FOR EVENT … OF …`
    pub event_handler: bool,
    /// The typed parameters, without those of an event or RAP handler.
    pub parameters: Vec<MethodParam>,
    /// `PREFERRED PARAMETER`, in upper case without `!`.
    pub preferred: Option<String>,
    /// The exception classes after `RAISING`, as written.
    pub raising: Vec<String>,
    /// The classic exceptions after `EXCEPTIONS`, as written.
    pub exceptions: Vec<String>,
}

/// The direction of a method parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamDirection {
    Importing,
    Exporting,
    Changing,
    Returning,
}

/// A parameter of a method definition; the name without the escape `!`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodParam {
    pub name: Ident,
    pub direction: ParamDirection,
    /// `OPTIONAL` or `DEFAULT`
    pub optional: bool,
    /// `VALUE( … )`
    pub by_value: bool,
}

/// The section a component is declared in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visibility {
    Public,
    Protected,
    Private,
}

/// Whether an attribute is an instance attribute, a static one or a
/// constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeLevel {
    Instance,
    Static,
    Constant,
}

/// `DATA`, `CLASS-DATA` or `CONSTANTS` in a class or interface definition;
/// a structure `BEGIN OF … END OF` is one attribute.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Attribute {
    pub name: Ident,
    pub visibility: Visibility,
    /// `READ-ONLY`
    pub read_only: bool,
    pub level: AttributeLevel,
}

/// `INTERFACES` in a class definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Implementing {
    pub name: Ident,
    /// `PARTIALLY IMPLEMENTED`
    pub partial: bool,
    /// `ALL METHODS ABSTRACT`
    pub all_abstract: bool,
    /// `ABSTRACT METHODS m1 m2`, in upper case.
    pub abstract_methods: Vec<String>,
}

/// `ALIASES name FOR component`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Alias {
    pub name: String,
    pub component: String,
}

/// `CLASS … DEFINITION` with its sections.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClassDef {
    pub name: Ident,
    pub is_abstract: bool,
    pub for_testing: bool,
    /// `DURATION …` or `RISK LEVEL …`
    pub duration_or_risk: bool,
    /// `DEFINITION PUBLIC`: a global class.
    pub is_global: bool,
    pub is_final: bool,
    /// `SHARED MEMORY ENABLED`
    pub shared_memory: bool,
    pub superclass: Option<String>,
    pub interfaces: Vec<Implementing>,
    pub methods: Vec<MethodDef>,
    pub aliases: Vec<Alias>,
    pub attributes: Vec<Attribute>,
    pub constants: Vec<Constant>,
}

/// `CLASS … IMPLEMENTATION` with the methods it implements.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClassImpl {
    pub name: Ident,
    /// Where `CLASS … IMPLEMENTATION.` ends, for inserting methods.
    pub header_end: u32,
    pub methods: Vec<Ident>,
}

/// `INTERFACE … ` with its components.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InterfaceDef {
    pub name: Ident,
    /// `INTERFACE … PUBLIC`: a global interface.
    pub is_global: bool,
    pub interfaces: Vec<String>,
    pub methods: Vec<MethodDef>,
    pub aliases: Vec<Alias>,
    pub attributes: Vec<Attribute>,
}

/// The trimmed text of the first `<tag>…</tag>` in a metadata file.
fn xml_element<'t>(text: &'t str, tag: &str) -> Option<&'t str> {
    let open = format!("<{tag}>");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find("</")?;
    let value = text[start..end].trim();
    (!value.is_empty()).then_some(value)
}

/// A key field of a table, as far as the client check needs it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TableKey {
    /// `.INCLUDE` of the structure (`PRECFIELD`), in upper case.
    Include(String),
    /// A field: whether it is a client field (type `CLNT`, or data element
    /// `MANDT` without type); `None` when the metadata does not say.
    Field(Option<bool>),
}

fn table_keys(text: &str) -> Vec<TableKey> {
    let mut out = Vec::new();
    for field in crate::xml::blocks(text, "DD03P") {
        if xml_element(field, "KEYFLAG") != Some("X") {
            continue;
        }
        let name = xml_element(field, "FIELDNAME").unwrap_or("");
        if name == ".INCLUDE" || name.starts_with(".INCLU-") {
            let prec = xml_element(field, "PRECFIELD")
                .unwrap_or("")
                .to_ascii_uppercase();
            out.push(TableKey::Include(prec));
            continue;
        }
        let client = match xml_element(field, "DATATYPE") {
            Some(t) => Some(t == "CLNT"),
            None => xml_element(field, "ROLLNAME")
                .is_some_and(|r| r.eq_ignore_ascii_case("MANDT"))
                .then_some(true),
        };
        out.push(TableKey::Field(client));
        break;
    }
    out
}

/// `INCLUDE name [IF FOUND]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IncludeRef {
    /// In upper case.
    pub name: String,
    /// The statement.
    pub span: Span,
    pub if_found: bool,
}

/// The kind of a data definition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CdsKind {
    /// `define view entity … as select`
    ViewEntity,
    /// `define view … as select` (DDIC-based)
    View,
    /// `define [root] view entity … as projection on`
    Projection,
    /// Abstract and custom entities, table functions, hierarchies, …
    #[default]
    Other,
}

/// What a data definition defines, for the checks of other data
/// definitions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CdsInfo {
    pub kind: CdsKind,
    /// `define root …`
    pub root: bool,
    /// `define writable …`
    pub writable: bool,
    /// The fields of the result, in upper case: the alias, else the last
    /// name of a path (the first for `redirected to`), the name of a
    /// virtual element; without associations.
    pub fields: Vec<String>,
    /// Associations among the elements, in upper case.
    pub exposed_associations: Vec<String>,
    /// The declared parameters, as written.
    pub parameters: Vec<String>,
    /// The targets of compositions and associations `to parent`, in upper
    /// case.
    pub bo_targets: Vec<String>,
    /// The definition has a composition or an association `to parent`.
    pub bo_part: bool,
}

fn cds_words(node: &kirigami_parser::cds::SyntaxNode) -> impl Iterator<Item = String> + use<> {
    node.children_with_tokens()
        .filter_map(kirigami_parser::NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
}

impl CdsInfo {
    pub fn of(def: &kirigami_parser::cds::ast::Definition) -> CdsInfo {
        use kirigami_parser::cds::SyntaxKind as C;
        use kirigami_parser::cds::ast::AstNode as _;
        let node = def.syntax();
        let projection = node.children().any(|n| n.kind() == C::ProjectionSource);
        let kind = match def.kind() {
            C::ViewEntityDef | C::ViewDef if projection => CdsKind::Projection,
            C::ViewEntityDef => CdsKind::ViewEntity,
            C::ViewDef => CdsKind::View,
            _ => CdsKind::Other,
        };
        let head: Vec<String> = cds_words(node)
            .take_while(|w| w != "AS" && w != "{")
            .collect();
        let mut info = CdsInfo {
            kind,
            root: def.is_root(),
            writable: head.iter().any(|w| w == "WRITABLE"),
            ..CdsInfo::default()
        };
        let associations: Vec<String> = def
            .associations()
            .filter_map(|a| a.name())
            .map(|n| n.to_ascii_uppercase())
            .collect();
        for a in def.associations() {
            let words: Vec<String> = cds_words(a.syntax()).collect();
            let parent = words.iter().any(|w| w == "PARENT");
            if a.is_composition() || parent {
                info.bo_part = true;
                if let Some(t) = a.target() {
                    info.bo_targets.push(t.to_ascii_uppercase());
                }
            }
        }
        for e in def.elements() {
            let redirected = e.syntax().children().any(|n| n.kind() == C::RedirectedTo);
            let name = e.alias().or_else(|| {
                let expr = e.syntax().children().find(|n| n.kind() == C::PathExpr)?;
                let names: Vec<String> = expr
                    .children_with_tokens()
                    .filter_map(kirigami_parser::NodeOrToken::into_token)
                    .filter(|t| matches!(t.kind(), C::Ident | C::DollarIdent))
                    .map(|t| t.text().to_string())
                    .collect();
                if redirected {
                    names.first().cloned()
                } else {
                    names.last().cloned()
                }
            });
            let Some(name) = name else { continue };
            let upper = name.to_ascii_uppercase();
            if associations.contains(&upper) {
                info.exposed_associations.push(upper);
            } else {
                info.fields.push(upper);
            }
        }
        if let Some(list) = node.children().find(|n| n.kind() == C::ParamList) {
            for p in list.children().filter(|n| n.kind() == C::Param) {
                if let Some(t) = p
                    .children_with_tokens()
                    .filter_map(kirigami_parser::NodeOrToken::into_token)
                    .find(|t| t.kind() == C::Ident)
                {
                    info.parameters.push(t.text().to_string());
                }
            }
        }
        info
    }
}

/// What a file declares.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FileInfo {
    pub classes: Vec<ClassDef>,
    pub implementations: Vec<ClassImpl>,
    pub interfaces: Vec<InterfaceDef>,
    /// The metadata of a program says it is an include (`<SUBC>I</SUBC>`).
    pub program_include: bool,
    /// The class category from the metadata (`<CATEGORY>10</CATEGORY>`).
    pub class_category: Option<String>,
    /// The metadata marks a proxy class or interface (`<CLSPROXY>X</CLSPROXY>`).
    pub proxy: bool,
    /// The function group of a maintenance view object (`TOBJ`, `<AREA>`),
    /// in upper case.
    pub maintenance_area: Option<String>,
    /// The metadata of a program says it is a module pool (`<SUBC>M</SUBC>`).
    pub module_pool: bool,
    /// The description of a class or interface (`DESCRIPT` of `VSEOCLASS`
    /// or `VSEOINTERF`; empty if the element has none, `None` without such
    /// an element), of a domain or data element (`DDTEXT` of `DD01V` or
    /// `DD04V`).
    pub description: Option<String>,
    /// The original language of a class or interface (`LANGU` in the same
    /// element).
    pub language: Option<String>,
    /// The file is object metadata (`*.xml`).
    pub metadata: bool,
    /// The names of the forms the file defines, in order.
    pub forms: Vec<Ident>,
    /// The messages of a message class (`T100`), in order.
    pub messages: Vec<crate::xml::T100Message>,
    /// The first statement of an ABAP file, comments counting.
    pub first_statement: Option<Span>,
    /// The messages that `MESSAGE` and `RAISE … MESSAGE` refer to
    /// statically: message class (upper case) and number.
    pub message_refs: Vec<(String, String)>,
    /// The methods the file calls statically, in upper case, sorted,
    /// without duplicates: `M` for `m( )`, `me->m( )` and `x=>m( )`,
    /// `->M` for `x->m( )`, `INTF~M` for `intf~m( )`.
    pub method_calls: Vec<String>,
    /// The names that may refer to a class or interface as abaplint's
    /// object-oriented references do, in upper case, without duplicates:
    /// `TYPE REF TO x`, `TYPE x=>t`, `TYPE x~t`, `INHERITING FROM x`,
    /// `FRIENDS x`, `INTERFACES x`, `RAISING x`, `ALIASES a FOR x~m`,
    /// `VALUE x=>c`. In abaplint's order: per class or interface definition
    /// its head and `INTERFACES` first, then the other components, events
    /// and methods.
    pub oo_refs: Vec<String>,
    /// The fixed values of a domain (`DD07V_TAB`, `DOMVALUE_L`), in order.
    pub domain_values: Vec<String>,
    /// The ABAP source has syntax errors (set by the engine, which has the
    /// parse result).
    pub syntax_errors: bool,
    /// The key fields of a table (`DD03P` with `KEYFLAG X`) up to the first
    /// one that is no include.
    pub table_keys: Vec<TableKey>,
    /// The `INCLUDE` statements of an ABAP source.
    pub includes: Vec<IncludeRef>,
    /// The includes a function group lists (`INCLUDES`, `SOBJ_NAME`), in
    /// upper case.
    pub fugr_includes: Vec<String>,
    /// The screen numbers of a program or function group (`DYNPROS`,
    /// `HEADER`, `SCREEN`), padded to four digits.
    pub dynpros: Vec<String>,
    /// The entity a data definition defines (not for `extend`), in upper
    /// case.
    pub cds_entity: Option<String>,
    /// `@AbapCatalog.sqlViewName` of a data definition, in upper case.
    pub cds_sql_view: Option<String>,
    /// What a data definition without parser errors defines.
    pub cds: Option<CdsInfo>,
    /// The table metadata sets `<CLIDEP>X</CLIDEP>`.
    pub table_client_dependent: bool,
    /// The metadata of a class sets `<WITH_UNIT_TESTS>X</WITH_UNIT_TESTS>`.
    pub with_unit_tests: bool,
    /// The function modules of a function group (`FUNCTIONS`).
    pub function_modules: Vec<FunctionModule>,
    /// The keys of the selection texts of a program (`TPOOL` entries with
    /// `ID` `S`), in upper case.
    pub selection_texts: Vec<String>,
    /// The text symbols of a program, class or function group (`TPOOL`
    /// entries with `ID` `I`): key in upper case and text.
    pub text_symbols: Vec<(String, String)>,
    /// The URL of a MIME object (`SMIM`, `URL`), as written.
    pub mime_url: Option<String>,
    /// The MIME object is a folder (`<FOLDER>X</FOLDER>`).
    pub mime_folder: bool,
    /// The macros the ABAP source defines, in order.
    pub macros: Vec<MacroDef>,
    /// The names of what the statements of the source may call as macros
    /// (macro calls and unknown statements), in upper case.
    pub macro_calls: Vec<String>,
    /// What an ABAP source declares and which names it mentions where.
    pub symbols: crate::symbols::Symbols,
    /// The dictionary objects that the dictionary object of this metadata
    /// refers to by name (domain, data elements, included tables, row
    /// type, view tables), in upper case, as `DOMA NAME` or `* NAME`.
    pub ddic_refs: Vec<String>,
    /// The definition of a dictionary object, from its metadata.
    pub ddic: Option<crate::ddic::DdicDef>,
}

/// The prefix of the [`FileInfo::mention_keys`] of dictionary references.
pub const DDIC_PREFIX: &str = "%D ";

impl FileInfo {
    /// The names the registry indexes for this file: the members and types
    /// an ABAP source mentions and, with [`DDIC_PREFIX`], the dictionary
    /// objects metadata refers to.
    pub fn mention_keys(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .symbols
            .member_names()
            .into_iter()
            .map(str::to_string)
            .collect();
        out.extend(self.ddic_refs.iter().map(|r| format!("{DDIC_PREFIX}{r}")));
        out
    }
}

/// The dictionary objects a dictionary object's metadata refers to:
/// `DOMA NAME` for the domain of a data element, `* NAME` for the other
/// references, which name no domain.
fn ddic_refs(text: &str) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut add = |kind: &str, v: Option<&str>| {
        if let Some(v) = v {
            let v = crate::xml::unescape(v).trim().to_ascii_uppercase();
            if !v.is_empty() {
                out.insert(format!("{kind} {v}"));
            }
        }
    };
    for b in crate::xml::blocks(text, "DD04V") {
        match xml_element(b, "REFKIND") {
            Some("D") => add("DOMA", xml_element(b, "DOMNAME")),
            Some("R") => add("*", xml_element(b, "DOMNAME")),
            _ => {}
        }
    }
    for (block, fields) in [
        ("DD03P", &["ROLLNAME", "PRECFIELD", "CHECKTABLE"][..]),
        ("DD40V", &["ROWTYPE"][..]),
        ("DD26V", &["TABNAME"][..]),
        ("DD27P", &["TABNAME", "ROLLNAME"][..]),
        ("DD26E", &["TABNAME"][..]),
    ] {
        for b in crate::xml::blocks(text, block) {
            for f in fields {
                add("*", xml_element(b, f));
            }
        }
    }
    // the parameter types of function modules
    for block in ["RSIMP", "RSEXP", "RSCHA", "RSTBL"] {
        for b in crate::xml::blocks(text, block) {
            for f in ["TYP", "DBFIELD", "DBSTRUCT"] {
                add(
                    "*",
                    xml_element(b, f).map(|v| v.split('-').next().unwrap_or(v)),
                );
            }
        }
    }
    // the table of a maintenance and transport object
    for b in crate::xml::blocks(text, "OBJH") {
        if xml_element(b, "OBJECTTYPE") == Some("S") {
            add("*", xml_element(b, "OBJECTNAME"));
        }
    }
    out.into_iter().collect()
}

/// A macro definition (`DEFINE`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct MacroDef {
    /// In upper case.
    pub name: String,
    /// The first words of the statements of the body, in upper case: what
    /// the body may call as macros.
    pub calls: Vec<String>,
}

/// The first words of the statements of a macro body.
fn body_calls(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = true;
    for line in body.lines() {
        let line = match line.find('"') {
            Some(i) => &line[..i],
            None => line,
        };
        if line.starts_with('*') {
            continue;
        }
        for word in line.split_whitespace() {
            if start {
                let name: String = word
                    .chars()
                    .take_while(|c| !matches!(c, ':' | '.' | ',' | '('))
                    .collect();
                if !name.is_empty() {
                    out.push(name.to_uppercase());
                }
            }
            start = word.ends_with('.');
        }
    }
    out
}

/// A function module as the function group's metadata defines it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FunctionModule {
    /// `FUNCNAME`, as written.
    pub name: String,
    /// The parameters: importing, changing, exporting, then tables.
    pub parameters: Vec<(String, FmDirection)>,
    /// The importing, changing and exporting parameters with their typing.
    pub typed: Vec<FmParameter>,
    /// `GLOBAL_FLAG`: the obsolete global parameters.
    pub global_parameters: bool,
    /// `SHORT_TEXT`, the description.
    pub short_text: Option<String>,
    /// The classic exceptions (`RSEXC`), as written.
    pub exceptions: Vec<String>,
    /// `EXCEPTION_CLASSES`: the exceptions are classes.
    pub class_based: bool,
    /// `REMOTE_CALL` is `R`: the function module is remote-enabled (RFC).
    pub remote_call: bool,
}

/// A function module parameter with its typing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FmParameter {
    /// In upper case.
    pub name: String,
    pub direction: FmDirection,
    /// `REFERENCE`: passed by reference.
    pub reference: bool,
    /// `TYP`, else `DBFIELD` (`TABLE-FIELD`), in upper case.
    pub ty: Option<String>,
}

/// The direction of a function module parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FmDirection {
    Importing,
    Changing,
    Exporting,
    Tables,
}

fn function_modules(text: &str) -> Vec<FunctionModule> {
    let Some(functions) = crate::xml::element(text, "FUNCTIONS") else {
        return Vec::new();
    };
    crate::xml::blocks(functions, "item")
        .into_iter()
        .map(|item| {
            let mut parameters = Vec::new();
            let mut typed = Vec::new();
            for (list, entry, direction) in [
                ("IMPORT", "RSIMP", FmDirection::Importing),
                ("CHANGING", "RSCHA", FmDirection::Changing),
                ("EXPORT", "RSEXP", FmDirection::Exporting),
            ] {
                let Some(list) = crate::xml::element(item, list) else {
                    continue;
                };
                for p in crate::xml::blocks(list, entry) {
                    let Some(name) = xml_element(p, "PARAMETER") else {
                        continue;
                    };
                    typed.push(FmParameter {
                        name: crate::xml::unescape(name.trim()).to_ascii_uppercase(),
                        direction,
                        reference: xml_element(p, "REFERENCE").is_some_and(|r| r.trim() == "X"),
                        ty: xml_element(p, "TYP")
                            .or_else(|| xml_element(p, "DBFIELD"))
                            .map(|t| t.trim().to_ascii_uppercase())
                            .filter(|t| !t.is_empty()),
                    });
                }
            }
            for (list, entry, direction) in [
                ("IMPORT", "RSIMP", FmDirection::Importing),
                ("CHANGING", "RSCHA", FmDirection::Changing),
                ("EXPORT", "RSEXP", FmDirection::Exporting),
                ("TABLES", "RSTBL", FmDirection::Tables),
            ] {
                let Some(list) = crate::xml::element(item, list) else {
                    continue;
                };
                for p in crate::xml::blocks(list, entry) {
                    if let Some(name) = xml_element(p, "PARAMETER") {
                        parameters.push((crate::xml::unescape(name.trim()), direction));
                    }
                }
            }
            FunctionModule {
                name: xml_element(item, "FUNCNAME")
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                parameters,
                typed,
                global_parameters: xml_element(item, "GLOBAL_FLAG")
                    .is_some_and(|f| f.trim() == "X"),
                short_text: xml_element(item, "SHORT_TEXT").map(crate::xml::unescape),
                // `<EXCEPTION><RSEXC><EXCEPTION>name</EXCEPTION>…`: the
                // entries directly, the list has the same element name
                exceptions: crate::xml::blocks(item, "RSEXC")
                    .into_iter()
                    .filter_map(|e| xml_element(e, "EXCEPTION"))
                    .map(|e| crate::xml::unescape(e.trim()))
                    .collect(),
                class_based: xml_element(item, "EXCEPTION_CLASSES")
                    .is_some_and(|f| f.trim() == "X"),
                remote_call: xml_element(item, "REMOTE_CALL").is_some_and(|f| f.trim() == "R"),
            }
        })
        .collect()
}

impl FileInfo {
    pub fn class(&self, name: &str) -> Option<&ClassDef> {
        self.classes.iter().find(|c| c.name.is(name))
    }

    pub fn implementation(&self, name: &str) -> Option<&ClassImpl> {
        self.implementations.iter().find(|c| c.name.is(name))
    }

    pub fn interface(&self, name: &str) -> Option<&InterfaceDef> {
        self.interfaces.iter().find(|c| c.name.is(name))
    }

    /// What object metadata (`*.xml`) says.
    pub fn of_xml(text: &str) -> FileInfo {
        FileInfo {
            ddic_refs: ddic_refs(text),
            ddic: crate::ddic::DdicDef::parse(text),
            program_include: text.contains("<SUBC>I</SUBC>"),
            module_pool: text.contains("<SUBC>M</SUBC>"),
            metadata: true,
            table_keys: table_keys(text),
            function_modules: function_modules(text),
            dynpros: crate::xml::element(text, "DYNPROS")
                .map(|d| {
                    crate::xml::blocks(d, "HEADER")
                        .into_iter()
                        .map(|h| format!("{:0>4}", xml_element(h, "SCREEN").unwrap_or("")))
                        .collect()
                })
                .unwrap_or_default(),
            fugr_includes: crate::xml::element(text, "INCLUDES")
                .map(|i| {
                    crate::xml::blocks(i, "SOBJ_NAME")
                        .into_iter()
                        .map(|n| n.trim().to_ascii_uppercase())
                        .collect()
                })
                .unwrap_or_default(),
            table_client_dependent: crate::xml::element(text, "DD02V")
                .is_some_and(|d| xml_element(d, "CLIDEP") == Some("X")),
            with_unit_tests: text.contains("<WITH_UNIT_TESTS>X</WITH_UNIT_TESTS>"),
            messages: crate::xml::t100_messages(text),
            domain_values: crate::xml::element(text, "DD07V_TAB")
                .map(|t| {
                    crate::xml::blocks(t, "DD07V")
                        .into_iter()
                        .map(|v| crate::xml::unescape(xml_element(v, "DOMVALUE_L").unwrap_or("")))
                        .collect()
                })
                .unwrap_or_default(),
            description: crate::xml::element(text, "VSEOCLASS")
                .or_else(|| crate::xml::element(text, "VSEOINTERF"))
                .map(|v| crate::xml::element(v, "DESCRIPT").unwrap_or("").to_string())
                .or_else(|| {
                    crate::xml::element(text, "DD01V")
                        .or_else(|| crate::xml::element(text, "DD04V"))
                        .and_then(|v| crate::xml::element(v, "DDTEXT"))
                        .map(crate::xml::unescape)
                }),
            language: crate::xml::element(text, "VSEOCLASS")
                .or_else(|| crate::xml::element(text, "VSEOINTERF"))
                .and_then(|v| crate::xml::element(v, "LANGU"))
                .map(str::to_string),
            class_category: xml_element(text, "CATEGORY").map(str::to_string),
            proxy: xml_element(text, "CLSPROXY").is_some_and(|v| v.chars().count() == 1),
            maintenance_area: xml_element(text, "AREA").map(str::to_ascii_uppercase),
            mime_url: crate::xml::element(text, "asx:values")
                .and_then(|v| crate::xml::element(v, "URL"))
                .map(crate::xml::unescape),
            mime_folder: crate::xml::element(text, "asx:values")
                .and_then(|v| crate::xml::element(v, "FOLDER"))
                .is_some_and(|f| f == "X"),
            selection_texts: crate::xml::element(text, "TPOOL")
                .map(|t| {
                    crate::xml::blocks(t, "item")
                        .into_iter()
                        .filter(|i| xml_element(i, "ID") == Some("S"))
                        .filter_map(|i| xml_element(i, "KEY"))
                        .map(|k| crate::xml::unescape(k).to_uppercase())
                        .collect()
                })
                .unwrap_or_default(),
            text_symbols: crate::xml::element(text, "TPOOL")
                .map(|t| {
                    crate::xml::blocks(t, "item")
                        .into_iter()
                        .filter(|i| {
                            xml_element(i, "ID").is_some_and(|id| id.eq_ignore_ascii_case("I"))
                        })
                        .filter_map(|i| {
                            let key = xml_element(i, "KEY")?;
                            let entry = xml_element(i, "ENTRY")
                                .map(crate::xml::unescape)
                                .unwrap_or_default();
                            Some((crate::xml::unescape(key).to_uppercase(), entry.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            ..FileInfo::default()
        }
    }

    /// What a data definition defines.
    pub fn of_cds(file: &kirigami_parser::cds::ast::SourceFile) -> FileInfo {
        let Some(def) = file.definitions().next() else {
            return FileInfo::default();
        };
        if def.kind() == kirigami_parser::cds::SyntaxKind::ExtendDef {
            return FileInfo::default();
        }
        let sql_view = file
            .annotations()
            .filter(|a| a.name().eq_ignore_ascii_case("AbapCatalog.sqlViewName"))
            .filter_map(|a| a.value())
            .find_map(|v| {
                let text = v.text().to_string();
                let inner = text
                    .trim()
                    .strip_prefix('\'')?
                    .strip_suffix('\'')?
                    .to_string();
                (!inner.is_empty()
                    && inner
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '/'))
                .then(|| inner.to_ascii_uppercase())
            });
        FileInfo {
            cds_entity: def.name().map(|n| {
                n.split_whitespace()
                    .collect::<String>()
                    .to_ascii_uppercase()
            }),
            cds_sql_view: sql_view,
            cds: Some(CdsInfo::of(&def)),
            ..FileInfo::default()
        }
    }

    /// What an ABAP source declares.
    pub fn of_abap(file: &SourceFile) -> FileInfo {
        let mut info = FileInfo::default();
        for block in file.blocks() {
            match block.kind() {
                K::ClassDefinitionBlock => info.classes.extend(class_def(&block)),
                K::ClassImplementationBlock => info.implementations.extend(class_impl(&block)),
                K::InterfaceBlock => info.interfaces.extend(interface_def(&block)),
                K::FormBlock => info
                    .forms
                    .extend(block.opener().as_ref().and_then(first_ident)),
                _ => {}
            }
        }
        info.includes = file
            .syntax()
            .descendants()
            .filter(|n| n.kind() == K::IncludeStmt)
            .filter_map(Statement::cast)
            .filter_map(|stmt| include_ref(&stmt))
            .collect();
        info.first_statement = first_statement(file);
        info.symbols = crate::symbols::Symbols::of(file);
        for node in file.syntax().descendants() {
            match node.kind() {
                K::DefineBlock => {
                    let name = node
                        .children()
                        .find(|n| n.kind() == K::DefineStmt)
                        .and_then(|d| {
                            d.children_with_tokens()
                                .filter_map(|e| e.into_token())
                                .filter(|t| !t.kind().is_trivia())
                                .nth(1)
                        })
                        .map(|t| t.text().to_uppercase());
                    let body: String = node
                        .children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| t.kind() == K::Opaque)
                        .map(|t| t.text().to_string())
                        .collect();
                    if let Some(name) = name {
                        info.macros.push(MacroDef {
                            name,
                            calls: body_calls(&body),
                        });
                    }
                }
                K::MessageStmt | K::RaiseExceptionStmt => {
                    if let Some(spec) = node.children().find(|n| n.kind() == K::MessageSpec)
                        && let Some(r) = message_reference(&spec)
                    {
                        info.message_refs.push((r.class, r.number));
                    }
                }
                K::MacroCallStmt | K::UnknownStmt => {
                    if let Some(stmt) = Statement::cast(node.clone())
                        && let Some(t) = stmt.tokens().first()
                    {
                        info.macro_calls.push(t.text().to_uppercase());
                    }
                }
                _ => {}
            }
            if node.kind() == K::PathExpr {
                {
                    let parts: Vec<_> = node
                        .children_with_tokens()
                        .filter(|e| !e.kind().is_trivia())
                        .collect();
                    let call_method = node.parent().is_some_and(|p| p.kind() == K::CallMethodStmt);
                    for (i, e) in parts.iter().enumerate() {
                        let Some(t) = e.as_token() else { continue };
                        if t.kind() != K::Ident {
                            continue;
                        }
                        let args = parts.get(i + 1).is_some_and(|a| a.kind() == K::ArgList);
                        if args || (call_method && i + 1 == parts.len()) {
                            let name = t.text().trim_start_matches('!').to_ascii_uppercase();
                            let before = |k: usize| {
                                i.checked_sub(k)
                                    .and_then(|j| parts[j].as_token())
                                    .map(|t| t.text())
                            };
                            let call = match (before(1), before(2)) {
                                (Some("~"), Some(intf)) => {
                                    format!("{}~{name}", intf.to_ascii_uppercase())
                                }
                                (Some("->"), Some(r)) if i == 2 && r.eq_ignore_ascii_case("me") => {
                                    name
                                }
                                (Some("->"), _) => format!("->{name}"),
                                _ => name,
                            };
                            info.method_calls.push(call);
                        }
                    }
                }
            }
        }
        oo_refs(file.syntax(), &mut info.oo_refs);
        info.method_calls.sort_unstable();
        info.method_calls.dedup();
        info
    }
}

fn oo_refs(node: &SyntaxNode, out: &mut Vec<String>) {
    let first_ident = |n: &SyntaxNode| {
        n.children_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| !t.kind().is_trivia())
            .filter(|t| t.kind() == K::Ident)
            .map(|t| t.text().trim_start_matches('!').to_ascii_uppercase())
    };
    let selector = |n: &SyntaxNode, sel: &[&str]| {
        n.children_with_tokens()
            .filter_map(|e| e.into_token())
            .any(|t| sel.contains(&t.text()))
    };
    let mut push = |name: Option<String>| {
        if let Some(name) = name
            && !out.contains(&name)
        {
            out.push(name);
        }
    };
    match node.kind() {
        K::ClassDefinitionBlock | K::InterfaceBlock => {
            let stmts: Vec<SyntaxNode> = node
                .descendants()
                .filter(|n| n.kind().is_statement())
                .collect();
            let rank = |n: &SyntaxNode| match n.kind() {
                K::ClassDefinitionStmt | K::InterfaceStmt | K::InterfacesStmt => 0,
                K::EventsStmt | K::ClassEventsStmt => 2,
                K::MethodsStmt | K::ClassMethodsStmt => 3,
                _ => 1,
            };
            for r in 0..4 {
                for s in stmts.iter().filter(|s| rank(s) == r) {
                    oo_refs(s, out);
                }
            }
            return;
        }
        K::TypeName => {
            let parent = node.parent();
            let kind = parent.as_ref().map(|p| p.kind());
            let after = |word: &str| {
                std::iter::successors(node.prev_sibling_or_token(), |e| e.prev_sibling_or_token())
                    .filter_map(|e| e.into_token())
                    .filter(|t| t.kind() == K::Keyword)
                    .any(|t| t.text().eq_ignore_ascii_case(word))
            };
            let counts = match kind {
                Some(K::TypeSpec) => {
                    selector(node, &["=>", "~"])
                        || std::iter::successors(node.prev_sibling_or_token(), |e| {
                            e.prev_sibling_or_token()
                        })
                        .filter_map(|e| e.into_token())
                        .find(|t| !t.kind().is_trivia())
                        .is_some_and(|t| t.text().eq_ignore_ascii_case("TO"))
                }
                Some(K::ClassDefinitionStmt | K::InterfacesStmt) => true,
                Some(K::MethodsStmt | K::ClassMethodsStmt) => after("RAISING"),
                _ => false,
            };
            if counts {
                push(first_ident(node));
            }
            return;
        }
        K::Name
            if node.parent().is_some_and(|p| p.kind() == K::AliasesStmt)
                && selector(node, &["~"]) =>
        {
            push(first_ident(node));
            return;
        }
        K::PathExpr
            if node.parent().is_some_and(|p| p.kind() == K::ConstantsStmt)
                && selector(node, &["=>"]) =>
        {
            push(first_ident(node));
            return;
        }
        _ => {}
    }
    for c in node.children() {
        oo_refs(&c, out);
    }
}

/// A static message reference: `e001(zcls)` or `ID 'ZCLS' TYPE … NUMBER '001'`.
pub struct MessageReference {
    /// The first token of the message specification.
    pub token: SyntaxToken,
    /// In upper case.
    pub class: String,
    pub number: String,
}

/// The text of a character literal without its quotes.
fn msg_literal(node: &SyntaxNode) -> Option<String> {
    let text = node.text().to_string();
    let text = text.trim();
    (text.len() >= 2 && text.starts_with('\'') && text.ends_with('\''))
        .then(|| text[1..text.len() - 1].to_string())
}

/// The reference in a `MessageSpec`, if it names class and number statically.
/// The message a `MessageSpec` node refers to statically.
pub fn message_reference(spec: &SyntaxNode) -> Option<MessageReference> {
    let first = msg_direct_tokens(spec).next()?;
    if first.kind() == K::Keyword && first.text().eq_ignore_ascii_case("ID") {
        // ID 'class' TYPE … NUMBER '001'
        let operands: Vec<SyntaxNode> = spec.children().collect();
        let class = msg_literal(operands.first()?)?.to_ascii_uppercase();
        let after_number = spec
            .children_with_tokens()
            .skip_while(|e| {
                !e.as_token()
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("NUMBER"))
            })
            .skip(1)
            .find_map(|e| e.into_node())?;
        let raw = after_number.text().to_string();
        let raw = raw.trim();
        let number = if raw.len() == 3 && raw.bytes().all(|b| b.is_ascii_digit()) {
            raw.to_string()
        } else {
            msg_literal(&after_number)?.to_ascii_uppercase()
        };
        return Some(MessageReference {
            token: first,
            class,
            number,
        });
    }
    // e001(class)
    let text = first.text();
    let b = text.as_bytes();
    let type_and_number =
        b.len() == 4 && b"iweaxsIWEAXS".contains(&b[0]) && b[1..].iter().all(u8::is_ascii_digit);
    if !type_and_number {
        return None;
    }
    let tokens: Vec<SyntaxToken> = msg_direct_tokens(spec).collect();
    let open = tokens.iter().position(|t| t.kind() == K::LParen)?;
    let close = tokens.iter().rposition(|t| t.kind() == K::RParen)?;
    let class: String = tokens[open + 1..close].iter().map(|t| t.text()).collect();
    Some(MessageReference {
        number: text[1..].to_string(),
        class: class.to_ascii_uppercase(),
        token: first,
    })
}

/// The number of values after `WITH`.
fn msg_direct_tokens(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
}

/// What abaplint sees as the first statement: a comment, or the first
/// statement up to its period.
fn first_statement(file: &SourceFile) -> Option<Span> {
    let first = file
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !matches!(t.kind(), K::Whitespace | K::Newline))?;
    let start = span_of(first.text_range());
    if first.kind().is_comment() {
        return Some(start);
    }
    let stmt = first.parent_ancestors().find_map(Statement::cast)?;
    let end = stmt
        .period()
        .map(|p| span_of(p.text_range()).end)
        .unwrap_or_else(|| span_of(kirigami_parser::abap::ast::trimmed_range(stmt.syntax())).end);
    Some(Span::new(start.start, end))
}

fn include_ref(stmt: &Statement) -> Option<IncludeRef> {
    let tokens = stmt.tokens();
    let name = tokens.get(1)?.text().to_ascii_uppercase();
    let words: Vec<String> = tokens
        .iter()
        .map(|t| t.text().to_ascii_uppercase())
        .collect();
    let start = span_of(tokens.first()?.text_range()).start;
    let end = span_of(tokens.last()?.text_range()).end;
    Some(IncludeRef {
        name,
        span: Span::new(start, end),
        if_found: has_seq(&words, &["IF", "FOUND"]),
    })
}

fn first_ident(stmt: &Statement) -> Option<Ident> {
    stmt.syntax()
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident)
        .map(|t| Ident::of_token(&t))
}

fn name_node(stmt: &Statement) -> Option<Ident> {
    stmt.syntax()
        .children()
        .find(|n| matches!(n.kind(), K::Name | K::TypeName))
        .map(|n| Ident::of_node(&n))
}

fn words(stmt: &Statement) -> Vec<String> {
    stmt.tokens()
        .iter()
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

/// `PUBLIC` that is not `CREATE PUBLIC`.
fn is_public(words: &[String]) -> bool {
    words
        .iter()
        .enumerate()
        .any(|(i, w)| w == "PUBLIC" && (i == 0 || words[i - 1] != "CREATE"))
}

fn has_seq(words: &[String], seq: &[&str]) -> bool {
    words
        .windows(seq.len())
        .any(|w| w.iter().zip(seq).all(|(a, b)| a == b))
}

/// The statements inside a block, nested ones included.
fn inner_statements(block: &Block) -> impl Iterator<Item = Statement> + use<> {
    block
        .syntax()
        .descendants()
        .skip(1)
        .filter_map(Statement::cast)
}

fn method_def(stmt: &Statement) -> Option<MethodDef> {
    let w = words(stmt);
    Some(MethodDef {
        name: name_node(stmt)?,
        is_abstract: w.iter().any(|x| x == "ABSTRACT"),
        is_static: w.iter().any(|x| x == "CLASS-METHODS"),
        redefinition: w.iter().any(|x| x == "REDEFINITION"),
        default_ignore: has_seq(&w, &["DEFAULT", "IGNORE"]),
        default_fail: has_seq(&w, &["DEFAULT", "FAIL"]),
        for_testing: has_seq(&w, &["FOR", "TESTING"]),
        visibility: section_of(stmt),
        event_handler: has_seq(&w, &["FOR", "EVENT"]),
        // RAP handlers (`FOR MODIFY`, `FOR VALIDATE …`) declare their
        // parameters in a syntax of their own
        parameters: if w.windows(2).any(|p| p[0] == "FOR" && p[1] != "TESTING") {
            Vec::new()
        } else {
            method_params(stmt)
        },
        preferred: preferred_parameter(stmt),
        raising: raising_classes(stmt.syntax()),
        exceptions: classic_exceptions(stmt.syntax()),
    })
}

/// The names after `EXCEPTIONS` in `METHODS`, as written.
fn classic_exceptions(stmt: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    let mut on = false;
    for e in stmt.children_with_tokens() {
        match e {
            kirigami_parser::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                on = t.text().eq_ignore_ascii_case("EXCEPTIONS");
            }
            kirigami_parser::NodeOrToken::Token(t) if on && t.kind() == K::Ident => {
                out.push(t.text().to_string());
            }
            kirigami_parser::NodeOrToken::Node(n) if on => {
                out.push(n.text().to_string().trim().to_string());
            }
            _ => {}
        }
    }
    out
}

/// The class names after `RAISING` in `METHODS` or `FORM`, as written.
pub fn raising_classes(stmt: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    let mut raising = false;
    for e in stmt.children_with_tokens() {
        match e {
            kirigami_parser::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                let w = t.text().to_ascii_uppercase();
                if w == "RAISING" {
                    raising = true;
                } else if w != "RESUMABLE" {
                    raising = false;
                }
            }
            kirigami_parser::NodeOrToken::Node(n) if raising && n.kind() == K::TypeName => {
                out.push(n.text().to_string().trim().to_string());
            }
            _ => {}
        }
    }
    out
}

/// The name after `PREFERRED PARAMETER`.
fn preferred_parameter(stmt: &Statement) -> Option<String> {
    let tokens: Vec<SyntaxToken> = stmt
        .syntax()
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect();
    let i = tokens.windows(2).position(|w| {
        w[0].text().eq_ignore_ascii_case("PREFERRED")
            && w[1].text().eq_ignore_ascii_case("PARAMETER")
    })?;
    tokens
        .get(i + 2)
        .map(|t| t.text().trim_start_matches('!').to_ascii_uppercase())
}

/// The parameters of `METHODS`: `Parameter` nodes after a direction
/// keyword, and the name in `RETURNING VALUE( … )`.
fn method_params(stmt: &Statement) -> Vec<MethodParam> {
    let unescape = |t: &SyntaxToken| {
        let mut id = Ident::of_token(t);
        // the span keeps the `!`, where abaplint reports
        if let Some(rest) = id.name.strip_prefix('!') {
            id.name = rest.to_string();
        }
        id
    };
    let mut out = Vec::new();
    let mut direction = None;
    let mut returning = false;
    for e in stmt.syntax().children_with_tokens() {
        match e {
            kirigami_parser::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                returning = false;
                direction = match t.text().to_ascii_uppercase().as_str() {
                    "IMPORTING" => Some(ParamDirection::Importing),
                    "EXPORTING" => Some(ParamDirection::Exporting),
                    "CHANGING" => Some(ParamDirection::Changing),
                    "RETURNING" => {
                        returning = true;
                        Some(ParamDirection::Returning)
                    }
                    "VALUE" if direction == Some(ParamDirection::Returning) => {
                        returning = true;
                        direction
                    }
                    "RAISING" | "EXCEPTIONS" => None,
                    _ => direction,
                };
            }
            kirigami_parser::NodeOrToken::Token(t) if t.kind() == K::Ident && returning => {
                out.push(MethodParam {
                    name: unescape(&t),
                    direction: ParamDirection::Returning,
                    optional: false,
                    by_value: true,
                });
                returning = false;
            }
            kirigami_parser::NodeOrToken::Node(n) if n.kind() == K::Parameter => {
                let Some(direction) = direction else {
                    continue;
                };
                let name = n
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident);
                let optional = n
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .any(|t| {
                        t.kind() == K::Keyword
                            && matches!(
                                t.text().to_ascii_uppercase().as_str(),
                                "OPTIONAL" | "DEFAULT"
                            )
                    });
                let by_value = n
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia())
                    .is_some_and(|t| {
                        t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE")
                    });
                if let Some(t) = name {
                    out.push(MethodParam {
                        name: unescape(&t),
                        direction,
                        optional,
                        by_value,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

fn alias(stmt: &Statement) -> Option<Alias> {
    Some(Alias {
        name: first_ident(stmt)?.name,
        component: stmt
            .syntax()
            .children()
            .find(|n| n.kind() == K::Name)
            .map(|n| Ident::of_node(&n).name)?,
    })
}

fn implementing(stmt: &Statement) -> Option<Implementing> {
    let w = words(stmt);
    let mut abstract_methods = Vec::new();
    if let Some(i) = w
        .windows(2)
        .position(|p| p[0] == "ABSTRACT" && p[1] == "METHODS")
    {
        for t in stmt.tokens().iter().skip(i + 2) {
            if t.kind() != K::Ident {
                break;
            }
            abstract_methods.push(t.text().to_ascii_uppercase());
        }
    }
    Some(Implementing {
        name: name_node(stmt)?,
        partial: has_seq(&w, &["PARTIALLY", "IMPLEMENTED"]),
        all_abstract: has_seq(&w, &["ALL", "METHODS", "ABSTRACT"]),
        abstract_methods,
    })
}

fn class_def(block: &Block) -> Option<ClassDef> {
    let opener = block.opener()?;
    let w = words(&opener);
    let superclass = opener
        .syntax()
        .children()
        .find(|n| n.kind() == K::TypeName)
        .filter(|_| has_seq(&w, &["INHERITING", "FROM"]))
        .map(|n| Ident::of_node(&n).name);
    let mut def = ClassDef {
        name: first_ident(&opener)?,
        is_abstract: opener
            .syntax()
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("ABSTRACT")),
        for_testing: has_seq(&w, &["FOR", "TESTING"]),
        shared_memory: has_seq(&w, &["SHARED", "MEMORY", "ENABLED"]),
        duration_or_risk: w.iter().any(|x| x == "DURATION") || has_seq(&w, &["RISK", "LEVEL"]),
        is_global: is_public(&w),
        is_final: w.iter().any(|x| x == "FINAL"),
        superclass,
        interfaces: Vec::new(),
        methods: Vec::new(),
        aliases: Vec::new(),
        attributes: attributes(block, false),
        constants: constants(block),
    };
    for stmt in inner_statements(block) {
        match stmt.kind() {
            K::MethodsStmt | K::ClassMethodsStmt => def.methods.extend(method_def(&stmt)),
            K::InterfacesStmt => def.interfaces.extend(implementing(&stmt)),
            K::AliasesStmt => def.aliases.extend(alias(&stmt)),
            _ => {}
        }
    }
    Some(def)
}

/// The attributes of a class or interface definition in order.
fn attributes(block: &Block, interface: bool) -> Vec<Attribute> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    for stmt in inner_statements(block) {
        let level = match stmt.kind() {
            K::DataStmt => AttributeLevel::Instance,
            K::ClassDataStmt => AttributeLevel::Static,
            K::ConstantsStmt => AttributeLevel::Constant,
            _ => continue,
        };
        let decl = stmt
            .syntax()
            .children()
            .find_map(kirigami_parser::abap::ast::Declaration::cast);
        let begin = decl.as_ref().is_some_and(|d| d.is_begin());
        let end = decl.as_ref().is_some_and(|d| d.is_end());
        if end {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth == 0 {
            let name = decl.as_ref().and_then(|d| {
                d.syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident)
                    .map(|t| Ident::of_token(&t))
            });
            if let Some(name) = name {
                let visibility = if interface {
                    Visibility::Public
                } else {
                    section_of(&stmt)
                };
                out.push(Attribute {
                    name,
                    visibility,
                    read_only: has_seq(&words(&stmt), &["READ-ONLY"]),
                    level,
                });
            }
        }
        if begin {
            depth += 1;
        }
    }
    out
}

fn constants(block: &Block) -> Vec<Constant> {
    let mut out = Vec::new();
    for stmt in inner_statements(block).filter(|s| s.kind() == K::ConstantsStmt) {
        let Some(decl) = stmt
            .syntax()
            .children()
            .find_map(kirigami_parser::abap::ast::Declaration::cast)
        else {
            continue;
        };
        if decl.is_begin() || decl.is_end() {
            continue;
        }
        let tokens: Vec<_> = decl
            .syntax()
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia())
            .collect();
        let Some(name) = tokens
            .iter()
            .find(|t| t.kind() == K::Ident)
            .map(Ident::of_token)
        else {
            continue;
        };
        let type_name = decl
            .syntax()
            .descendants()
            .find(|n| n.kind() == K::TypeName)
            .and_then(|n| n.first_token())
            .map(|t| t.text().to_string())
            .unwrap_or_default();
        let value = tokens
            .iter()
            .position(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("VALUE"))
            .and_then(|i| tokens.get(i + 1))
            .map(|t| {
                let chars: Vec<char> = t.text().chars().collect();
                if chars.len() < 2 {
                    String::new()
                } else {
                    chars[1..chars.len() - 1].iter().collect()
                }
            })
            .unwrap_or_default();
        out.push(Constant {
            name,
            type_name,
            value,
            visibility: section_of(&stmt),
        });
    }
    out
}

/// The visibility section a statement of a class definition is in.
fn section_of(stmt: &Statement) -> Visibility {
    stmt.syntax()
        .ancestors()
        .find(|a| a.kind() == K::SectionClause)
        .and_then(|section| section.children().find(|n| n.kind().is_statement()))
        .map_or(Visibility::Public, |opener| match opener.kind() {
            K::ProtectedSectionStmt => Visibility::Protected,
            K::PrivateSectionStmt => Visibility::Private,
            _ => Visibility::Public,
        })
}

fn class_impl(block: &Block) -> Option<ClassImpl> {
    let opener = block.opener()?;
    let header_end = opener
        .period()
        .map(|p| u32::from(p.text_range().end()))
        .unwrap_or_else(|| span_of(kirigami_parser::abap::ast::trimmed_range(opener.syntax())).end);
    let methods = inner_statements(block)
        .filter(|s| s.kind() == K::MethodStmt)
        .filter_map(|s| name_node(&s))
        .collect();
    Some(ClassImpl {
        name: first_ident(&opener)?,
        header_end,
        methods,
    })
}

fn interface_def(block: &Block) -> Option<InterfaceDef> {
    let opener = block.opener()?;
    let mut def = InterfaceDef {
        name: first_ident(&opener)?,
        is_global: is_public(&words(&opener)),
        interfaces: Vec::new(),
        methods: Vec::new(),
        aliases: Vec::new(),
        attributes: attributes(block, true),
    };
    for stmt in inner_statements(block) {
        match stmt.kind() {
            K::MethodsStmt | K::ClassMethodsStmt => def.methods.extend(method_def(&stmt)),
            K::InterfacesStmt => def.interfaces.extend(name_node(&stmt).map(|n| n.name)),
            K::AliasesStmt => def.aliases.extend(alias(&stmt)),
            _ => {}
        }
    }
    Some(def)
}
