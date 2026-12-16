//! `cds_check_syntax`: references from a data definition to other
//! dictionary objects, and semantic annotations.

use crate::{Context, Group, Interests, Meta, Rule, Source, declare_rule};
use abap_syntax::cds::Dialect;
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::cds::ast::AstNode;
use kirigami_parser::cds::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::ddic::{Ddic, DdicDef};
use kirigami_semantic::info::{CdsInfo, CdsKind};
use kirigami_semantic::Registry;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_check_syntax",
    title: "CDS Check Syntax",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Checks references of data definitions to other dictionary objects and semantic \
                  annotations: data sources, association targets and types must exist (reported only \
                  in the error namespace); fields of tables, DDIC views and data definitions must \
                  exist; parameters must be declared once, referenced ones must exist and those of \
                  a data source must be supplied; `ROOT` and transactional projections need a root \
                  entity or part of a composition; no path expression via an association whose `ON` \
                  condition uses a calculated element; amount and quantity fields of abstract \
                  entities need their reference annotations; labels have at most 60 characters; view \
                  entities do not use `@Semantics.unitOfMeasure` or `@Semantics.currencyCode`; \
                  `@Search.searchable: true` needs `@Search.defaultSearchElement: true`; reserved \
                  element names; `SOURCE_TYPE` in the abapGit XML (W, P, V) must match the source.",
    bad_example: "define view entity zfoo as select from ztab { key id, number }",
    good_example: "define view entity zfoo as select from ztab { key id, number as num }",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsCheckSyntax {}

const KNOWN_QUAN_DATA_ELEMENTS: &[&str] = &["MENGE_D"];
const KNOWN_CURR_DATA_ELEMENTS: &[&str] = &["BWERT", "DZWERT"];
const RESERVED_ELEMENT_NAMES: &[&str] = &["BEGIN", "NUMBER", "POSITION", "ZONE", "HANDLER", "SECTION"];
const MAX_LABEL_LENGTH: usize = 60;
const VIEW_ENTITY_FORBIDDEN_ANNOTATIONS: &[&str] = &["Semantics.unitOfMeasure", "Semantics.currencyCode"];

fn tokens(node: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> + use<> {
    node.children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
}

fn keyword(node: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    tokens(node).find(|t| matches!(t.kind(), K::Keyword | K::Ident) && t.text().eq_ignore_ascii_case(word))
}

/// The text without blanks.
fn compact(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_string())
        .collect()
}

/// The names of a path expression: `a.b.c`.
fn path_names(path: &SyntaxNode) -> Vec<SyntaxToken> {
    tokens(path)
        .filter(|t| matches!(t.kind(), K::Ident | K::DollarIdent))
        .collect()
}

/// The name of a data source as written: the tokens before parameters,
/// alias or path.
fn source_name(ds: &SyntaxNode) -> Option<(String, SyntaxToken, bool)> {
    let mut name = String::new();
    let mut first = None;
    let mut path = false;
    for e in ds.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
        match e {
            NodeOrToken::Token(t) if t.kind() == K::Dot => path = true,
            NodeOrToken::Token(t) if !path => {
                first.get_or_insert_with(|| t.clone());
                name.push_str(t.text());
            }
            NodeOrToken::Token(_) => {}
            NodeOrToken::Node(n) if n.kind() == K::PathFilter || n.kind() == K::ArgList => {}
            NodeOrToken::Node(_) => break,
        }
    }
    first.map(|f| (name, f, path))
}

fn alias_of(node: &SyntaxNode) -> Option<String> {
    let a = node.children().find(|n| n.kind() == K::Alias)?;
    tokens(&a).filter(|t| t.kind() == K::Ident).last().map(|t| t.text().to_string())
}

/// A data source of the select or projection.
struct DataSource {
    name: String,
    alias: Option<String>,
    token: SyntaxToken,
    path: bool,
    node: SyntaxNode,
    found: Found,
}

/// What a name refers to.
#[derive(Clone)]
enum Found {
    Table(Type),
    Cds(Option<CdsInfo>),
    Missing,
}

struct Checker<'a> {
    registry: &'a Registry,
    ddic: Ddic<'a>,
    out: Vec<(Span, String)>,
}

impl Checker<'_> {
    fn report(&mut self, at: &SyntaxToken, message: String) {
        let r = at.text_range();
        self.out.push((Span::new(r.start().into(), r.end().into()), message));
    }

    fn in_namespace(&self, name: &str) -> bool {
        self.ddic.in_error_namespace(name)
    }

    /// A data definition by its entity name, SQL view name or object name;
    /// the object name if found by entity name.
    fn ddls(&self, name: &str) -> Option<(Option<CdsInfo>, String, bool)> {
        let info_of = |id| self.registry.files_of(id).find_map(|(_, i)| i.cds.clone());
        if let Some((id, by_entity)) = self.registry.find_cds(name) {
            return Some((info_of(id), self.registry.object(id).name.to_string(), by_entity));
        }
        let id = self.registry.find("DDLS", name)?;
        Some((info_of(id), name.to_ascii_uppercase(), false))
    }

    fn table_or_view(&self, name: &str) -> Found {
        if self.registry.find("TABL", name).is_some() || self.registry.find("VIEW", name).is_some() {
            return Found::Table(self.ddic.lookup_table_or_view(name));
        }
        match self.ddls(name) {
            Some((info, _, _)) => Found::Cds(info),
            None => Found::Missing,
        }
    }

    fn sources(&mut self, def: &SyntaxNode) -> Vec<DataSource> {
        let mut out = Vec::new();
        for ds in def.descendants().filter(|n| n.kind() == K::DataSource) {
            let Some(parent) = ds.parent() else { continue };
            if !matches!(parent.kind(), K::SelectSource | K::JoinClause) {
                continue;
            }
            if ds.children().any(|c| c.kind() == K::CallExpr) {
                continue;
            }
            let Some((name, token, path)) = source_name(&ds) else { continue };
            let found = self.table_or_view(&name);
            if matches!(found, Found::Missing) && self.in_namespace(&name) {
                self.report(&token, format!("CDS source \"{name}\" not found"));
            }
            out.push(DataSource {
                alias: alias_of(&ds),
                name,
                token,
                path,
                node: ds,
                found,
            });
        }
        out
    }

    fn relations(&mut self, def: &SyntaxNode) {
        for a in def.descendants().filter(|n| n.kind() == K::AssociationDef) {
            let Some(ds) = a.children().find(|n| n.kind() == K::DataSource) else { continue };
            let Some((name, token, _)) = source_name(&ds) else { continue };
            if matches!(self.table_or_view(&name), Found::Missing) && self.in_namespace(&name) {
                self.report(&token, format!("CDS source \"{name}\" not found"));
            }
        }
    }

    /// The type names of `: type` and `cast( … as type )`: the name and its
    /// first token.
    fn type_names(def: &SyntaxNode) -> Vec<(String, SyntaxToken)> {
        let mut out = Vec::new();
        for n in def.descendants() {
            let toks: Vec<SyntaxToken> = match n.kind() {
                K::TypeRef => tokens(&n).filter(|t| t.kind() != K::Colon).collect(),
                // `… as name : localized`, which abaplint reads as a type
                K::Element => {
                    let all: Vec<SyntaxToken> = tokens(&n).collect();
                    match all.iter().position(|t| t.kind() == K::Colon) {
                        Some(i) if all.get(i + 1).is_some_and(|t| t.text().eq_ignore_ascii_case("localized")) => {
                            let t = all[i + 1].clone();
                            out.push((t.text().to_string(), t));
                            continue;
                        }
                        _ => continue,
                    }
                }
                K::CastExpr => {
                    let all: Vec<SyntaxToken> = tokens(&n).collect();
                    let Some(pos) = all.iter().rposition(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("as"))
                    else {
                        continue;
                    };
                    all[pos + 1..].to_vec()
                }
                _ => continue,
            };
            let name: Vec<SyntaxToken> = toks
                .into_iter()
                .take_while(|t| matches!(t.kind(), K::Ident | K::Dot))
                .collect();
            let Some(first) = name.first().cloned() else { continue };
            let text: String = name.iter().map(|t| t.text()).collect();
            out.push((text, first));
        }
        out
    }

    fn types(&mut self, def: &SyntaxNode) {
        for (name, token) in Self::type_names(def) {
            if name.is_empty() || name.to_ascii_uppercase().starts_with("ABAP.") {
                continue;
            }
            let found = ["DTEL", "TABL", "VIEW", "TTYP", "DDLS", "DRTY", "DOMA"]
                .iter()
                .any(|t| self.registry.find(t, &name).is_some())
                || self.ddls(&name).is_some();
            if !found && self.in_namespace(&name) {
                self.report(&token, format!("CDS type \"{name}\" not found"));
            }
        }
    }

    fn projected(def: &SyntaxNode) -> Option<(String, SyntaxToken)> {
        let src = def.children().find(|n| n.kind() == K::ProjectionSource)?;
        let ds = src.children().find(|n| n.kind() == K::DataSource)?;
        let (name, token, _) = source_name(&ds)?;
        Some((name, token))
    }

    /// Returns true if a finding was reported.
    fn root_projection(&mut self, def: &SyntaxNode) -> bool {
        let Some(root) = tokens(def)
            .take_while(|t| t.kind() == K::Keyword)
            .find(|t| t.text().eq_ignore_ascii_case("root"))
        else {
            return false;
        };
        let Some((name, _)) = Self::projected(def) else { return false };
        if let Found::Cds(info) = self.table_or_view(&name)
            && !info.is_some_and(|i| i.root)
        {
            self.report(&root, format!("ROOT keyword not valid since {name} is not a root property"));
            return true;
        }
        false
    }

    fn transactional_projection(&mut self, def: &SyntaxNode) {
        let head: Vec<SyntaxToken> = tokens(def).collect();
        if head.iter().any(|t| t.text().eq_ignore_ascii_case("transient")) {
            return;
        }
        let contract = head.iter().any(|t| t.text().eq_ignore_ascii_case("contract"));
        if contract && !head.iter().any(|t| t.text().eq_ignore_ascii_case("transactional_query")) {
            return;
        }
        let Some((name, token)) = Self::projected(def) else { return };
        let Some((Some(info), object, _)) = self.ddls(&name) else { return };
        if !matches!(info.kind, CdsKind::ViewEntity | CdsKind::View) || info.root || info.bo_part {
            return;
        }
        let mut candidates = vec![name.to_ascii_uppercase(), object.to_ascii_uppercase()];
        if let Some(id) = self.registry.find("DDLS", &object)
            && let Some(e) = self.registry.files_of(id).find_map(|(_, i)| i.cds_entity.clone())
        {
            candidates.push(e);
        }
        let targeted = self.registry.objects().iter().filter(|o| o.object_type == "DDLS").any(|o| {
            self.registry.find("DDLS", &o.name).is_some_and(|id| {
                self.registry
                    .files_of(id)
                    .filter_map(|(_, i)| i.cds.as_ref())
                    .any(|c| c.bo_targets.iter().any(|t| candidates.contains(t)))
            })
        });
        if !targeted {
            self.report(
                &token,
                format!(
                    "Transactional projection on {name} not possible, {name} is not a root entity or part of a composition"
                ),
            );
        }
    }

    fn calculated(expr: &SyntaxNode) -> bool {
        match expr.kind() {
            K::CastExpr => {
                let preserving = keyword(expr, "preserving").is_some();
                let operand_path = expr.children().next().is_some_and(|c| c.kind() == K::PathExpr);
                !(preserving && operand_path)
            }
            K::CaseExpr | K::BinaryExpr | K::ParenExpr | K::CallExpr | K::Literal => true,
            _ => false,
        }
    }

    /// Path expressions not inside another one or an annotation.
    fn outer_paths(node: &SyntaxNode, out: &mut Vec<SyntaxNode>) {
        for c in node.children() {
            match c.kind() {
                K::Annotation => {}
                K::PathExpr => out.push(c),
                _ => Self::outer_paths(&c, out),
            }
        }
    }

    fn calculated_association_paths(&mut self, def: &SyntaxNode) {
        let Some(block) = def.children().find(|n| n.kind() == K::Block) else { return };
        let elements: Vec<SyntaxNode> = block.children().filter(|n| n.kind() == K::Element).collect();
        let mut calculated: Vec<String> = Vec::new();
        for e in &elements {
            let Some(name) = alias_of(e) else { continue };
            if e.children().any(|c| Self::calculated(&c)) {
                calculated.push(name);
            }
        }
        if calculated.is_empty() {
            return;
        }
        let mut marked: Vec<(String, String)> = Vec::new();
        for a in def.children().filter(|n| n.kind() == K::AssociationDef) {
            let Some(ds) = a.children().find(|n| n.kind() == K::DataSource) else { continue };
            let Some(on) = a.children().find(|n| n.kind() == K::OnClause) else { continue };
            let Some((name, _, _)) = source_name(&ds) else { continue };
            let alias = alias_of(&ds).unwrap_or(name).to_ascii_uppercase();
            for p in on.descendants().filter(|n| n.kind() == K::PathExpr) {
                let names = path_names(&p);
                if names.len() != 2 || !names[0].text().eq_ignore_ascii_case("$projection") {
                    continue;
                }
                if let Some(c) = calculated.iter().find(|c| c.eq_ignore_ascii_case(names[1].text()))
                    && !marked.iter().any(|(a, _)| *a == alias)
                {
                    marked.push((alias.clone(), c.clone()));
                }
            }
        }
        if marked.is_empty() {
            return;
        }
        let mut usages: Vec<SyntaxNode> = elements;
        usages.extend(
            def.children()
                .filter(|n| matches!(n.kind(), K::WhereClause | K::GroupByClause | K::HavingClause)),
        );
        for u in usages {
            let mut paths = Vec::new();
            Self::outer_paths(&u, &mut paths);
            for p in paths {
                let names = path_names(&p);
                if names.len() < 2 {
                    continue;
                }
                let alias = names[0].text().to_string();
                if let Some((_, element)) = marked.iter().find(|(a, _)| a.eq_ignore_ascii_case(&alias)) {
                    let message =
                        format!("Path expression via {alias} not possible, its ON condition uses calculated element {element}");
                    self.report(&names[0], message);
                }
            }
        }
    }

    fn semantic_type(&self, type_name: &str) -> Option<&'static str> {
        let upper = type_name.to_ascii_uppercase();
        if upper == "ABAP.QUAN" || KNOWN_QUAN_DATA_ELEMENTS.contains(&upper.as_str()) {
            return Some("QUAN");
        }
        if upper == "ABAP.CURR" || KNOWN_CURR_DATA_ELEMENTS.contains(&upper.as_str()) {
            return Some("CURR");
        }
        let Some(DdicDef::DataElement { datatype, domname, .. }) = self.ddic.definition("DTEL", type_name) else {
            return None;
        };
        let mut datatype = datatype.to_ascii_uppercase();
        if datatype.is_empty()
            && let Some(DdicDef::Domain { datatype: d, .. }) = self.ddic.definition("DOMA", domname)
        {
            datatype = d.to_ascii_uppercase();
        }
        match datatype.as_str() {
            "QUAN" => Some("QUAN"),
            "CURR" => Some("CURR"),
            _ => None,
        }
    }

    fn field_annotations(&mut self, def: &SyntaxNode) {
        if def.kind() != K::AbstractEntityDef {
            return;
        }
        struct Field {
            name: String,
            token: SyntaxToken,
            annotations: Vec<String>,
            semantic: Option<&'static str>,
        }
        let mut fields: Vec<Field> = Vec::new();
        let Some(block) = def.children().find(|n| n.kind() == K::Block) else { return };
        for e in block.children().filter(|n| n.kind() == K::Element) {
            let Some(type_ref) = e.children().find(|n| n.kind() == K::TypeRef) else { continue };
            let Some(path) = e.children().find(|n| n.kind() == K::PathExpr) else { continue };
            let Some(token) = path_names(&path).into_iter().next() else { continue };
            let type_name: String = tokens(&type_ref)
                .filter(|t| t.kind() != K::Colon)
                .take_while(|t| matches!(t.kind(), K::Ident | K::Dot))
                .map(|t| t.text().to_string())
                .collect();
            let annotations = e
                .children()
                .filter(|n| n.kind() == K::Annotation)
                .filter(|a| tokens(a).next().is_some_and(|t| t.kind() == K::At))
                .map(|a| compact(&a))
                .collect();
            fields.push(Field {
                name: compact(&path),
                token,
                annotations,
                semantic: self.semantic_type(&type_name),
            });
        }
        let mut reported: Vec<String> = Vec::new();
        for f in &fields {
            let Some(semantic) = f.semantic else { continue };
            let quantity = semantic == "QUAN";
            let (reference_annotation, companion_annotation) = if quantity {
                ("@Semantics.quantity.unitOfMeasure", "@Semantics.unitOfMeasure: true")
            } else {
                ("@Semantics.amount.currencyCode", "@Semantics.currencyCode: true")
            };
            let Some(reference) = semantic_reference(&f.annotations, quantity) else {
                let kind = if quantity { "quantity" } else { "amount" };
                self.report(&f.token, format!("CDS {kind} field \"{}\" requires {reference_annotation}", f.name));
                continue;
            };
            let Some(companion) = fields.iter().find(|c| c.name.eq_ignore_ascii_case(&reference)) else {
                let kind = if quantity { "unit" } else { "currency" };
                self.report(
                    &f.token,
                    format!("CDS field \"{}\" references missing {kind} field \"{reference}\"", f.name),
                );
                continue;
            };
            let key = format!("{semantic}:{}", companion.name.to_ascii_uppercase());
            if !reported.contains(&key) && !companion_annotation_present(&companion.annotations, quantity) {
                self.report(&companion.token, format!("CDS field \"{}\" requires {companion_annotation}", companion.name));
                reported.push(key);
            }
        }
    }

    fn labels(&mut self, root: &SyntaxNode) {
        for a in root.descendants().filter(|n| n.kind() == K::Annotation) {
            let text = annotation_text(&a);
            let lower = text.to_ascii_lowercase();
            let head = lower.trim_start_matches('@').trim_start().trim_start_matches('<').trim_start();
            if !(lower.starts_with('@') && head.starts_with("endusertext")) {
                continue;
            }
            for label in labels_in(&text) {
                let len = label.chars().count();
                if len > MAX_LABEL_LENGTH
                    && let Some(first) = a.first_token()
                {
                    self.report(&first, format!("CDS label is {len} characters, maximum is {MAX_LABEL_LENGTH}"));
                }
            }
        }
    }

    fn view_entity_annotations(&mut self, root: &SyntaxNode, def: &SyntaxNode) {
        let select_view = matches!(def.kind(), K::ViewEntityDef | K::ViewDef)
            && !def.children().any(|n| n.kind() == K::ProjectionSource);
        if !select_view || keyword(def, "entity").is_none() {
            return;
        }
        for a in root.descendants().filter(|n| n.kind() == K::Annotation) {
            let normalized = normalized(&a);
            for forbidden in VIEW_ENTITY_FORBIDDEN_ANNOTATIONS {
                let upper = forbidden.to_ascii_uppercase();
                if !normalized.starts_with(&format!("@{upper}"))
                    && !normalized.starts_with(&format!("@{}", upper.replacen('.', ":{", 1)))
                {
                    continue;
                }
                if let Some(first) = a.first_token() {
                    self.report(&first, format!("Annotation {forbidden} is not allowed in view entities"));
                }
            }
        }
    }

    fn searchable(&mut self, root: &SyntaxNode) {
        let mut searchable: Option<SyntaxNode> = None;
        for a in root.descendants().filter(|n| n.kind() == K::Annotation) {
            let normalized = normalized(&a);
            if !normalized.starts_with("@SEARCH") {
                continue;
            }
            if has_flag(&normalized, "DEFAULTSEARCHELEMENT:TRUE") {
                return;
            }
            if searchable.is_none() && has_flag(&normalized, "SEARCHABLE:TRUE") {
                searchable = Some(a);
            }
        }
        if let Some(first) = searchable.and_then(|a| a.first_token()) {
            self.report(
                &first,
                "@Search.defaultSearchElement: true required on at least one element when @Search.searchable: true"
                    .to_string(),
            );
        }
    }

    fn reserved_names(&mut self, def: &SyntaxNode) {
        for e in def.descendants().filter(|n| n.kind() == K::Element) {
            if keyword(&e, "include").is_some() {
                continue;
            }
            let name = e
                .children()
                .find(|n| n.kind() == K::Alias)
                .and_then(|a| tokens(&a).filter(|t| t.kind() == K::Ident).last())
                .or_else(|| {
                    e.children()
                        .find(|n| n.kind() == K::PathExpr)
                        .and_then(|p| path_names(&p).into_iter().last())
                });
            let Some(name) = name else { continue };
            if RESERVED_ELEMENT_NAMES.contains(&name.text().to_ascii_uppercase().as_str()) {
                self.report(&name, format!("CDS element name \"{}\" is reserved", name.text()));
            }
        }
    }

    fn has_component(&self, found: &Found, name: &str) -> Option<bool> {
        match found {
            Found::Table(Type::Structure(s)) => Some(s.components.iter().any(|c| c.name.eq_ignore_ascii_case(name))),
            Found::Cds(Some(info)) if !info.fields.is_empty() => Some(
                info.fields.iter().chain(&info.exposed_associations).any(|f| f.eq_ignore_ascii_case(name)),
            ),
            _ => None,
        }
    }

    fn fields(&mut self, def: &SyntaxNode, sources: &[DataSource]) {
        // Union branches and path sources in joins are not structured by the parser.
        if def.children().any(|n| n.kind() == K::UnionClause)
            || def.children_with_tokens().any(|e| e.kind() == K::Ident || e.kind() == K::Dot)
        {
            return;
        }
        let associations: Vec<String> = def
            .descendants()
            .filter(|n| n.kind() == K::AssociationDef)
            .filter_map(|a| {
                let ds = a.children().find(|n| n.kind() == K::DataSource)?;
                let (name, _, _) = source_name(&ds)?;
                Some(alias_of(&ds).into_iter().chain([name]).collect::<Vec<_>>())
            })
            .flatten()
            .chain(def.descendants().filter(|n| n.kind() == K::Element).filter_map(|e| {
                e.children()
                    .any(|c| c.kind() == K::AssociationDef)
                    .then(|| e.children().find(|c| c.kind() == K::PathExpr).map(|p| compact(&p)))
                    .flatten()
            }))
            .collect();
        let named = |name: &str| associations.iter().any(|a| a.eq_ignore_ascii_case(name));
        let Some(block) = def.children().find(|n| n.kind() == K::Block) else { return };
        for e in block.descendants().filter(|n| n.kind() == K::Element) {
            let Some(path) = e.children().find(|n| n.kind() == K::PathExpr) else { continue };
            if e.children().any(|c| matches!(c.kind(), K::AssociationDef | K::TypeRef)) {
                continue;
            }
            let names = path_names(&path);
            let Some(first) = names.first() else { continue };
            let first_text = first.text();
            if tokens(&path).any(|t| t.text() == "*")
                || first_text.starts_with('$')
                || first_text.starts_with('#')
                || named(first_text)
            {
                continue;
            }
            if names.len() > 1 {
                let source = sources.iter().find(|s| {
                    s.alias.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(first_text))
                        || s.name.eq_ignore_ascii_case(first_text)
                });
                let Some(source) = source else { continue };
                if source.path {
                    continue;
                }
                let field = names[1].text();
                if self.has_component(&source.found, field) == Some(false) {
                    let entity = source.name.clone();
                    self.report(&names[1], format!("CDS field \"{field}\" not found in \"{entity}\""));
                }
                continue;
            }
            let [source] = sources else { continue };
            if source.path {
                continue;
            }
            if self.has_component(&source.found, first_text) == Some(false) {
                let entity = source.name.clone();
                self.report(first, format!("CDS field \"{first_text}\" not found in \"{entity}\""));
            }
        }
    }

    fn parameters(&mut self, def: &SyntaxNode, sources: &[DataSource]) {
        let mut declared: Vec<String> = Vec::new();
        if let Some(list) = def.children().find(|n| n.kind() == K::ParamList) {
            for p in list.children().filter(|n| n.kind() == K::Param) {
                let Some(t) = tokens(&p).find(|t| t.kind() == K::Ident) else { continue };
                if declared.iter().any(|d| d.eq_ignore_ascii_case(t.text())) {
                    self.report(&t, format!("CDS parameter \"{}\" declared more than once", t.text()));
                }
                declared.push(t.text().to_string());
            }
        }
        if def.kind() != K::ExtendDef {
            let mut references: Vec<SyntaxToken> = Vec::new();
            for n in def.descendants() {
                match n.kind() {
                    K::PathExpr => {
                        let names = path_names(&n);
                        if names.len() == 2 && names[0].text().eq_ignore_ascii_case("$parameters") {
                            references.push(names[1].clone());
                        }
                    }
                    K::ParamRef => references.extend(tokens(&n).find(|t| t.kind() == K::Ident)),
                    _ => {}
                }
            }
            references.sort_by_key(|t| t.text_range().start());
            for r in references {
                if !declared.iter().any(|d| d.eq_ignore_ascii_case(r.text())) {
                    self.report(&r, format!("CDS parameter \"{}\" not found", r.text()));
                }
            }
        }
        for s in sources {
            let entity_params: Option<Vec<String>> = match &s.found {
                Found::Table(_) => Some(Vec::new()),
                Found::Cds(_) => match self.ddls(&s.name) {
                    Some((Some(info), _, true)) => Some(info.parameters),
                    _ => None,
                },
                Found::Missing => None,
            };
            let Some(params) = entity_params else { continue };
            let supplied: Vec<SyntaxToken> = s
                .node
                .children()
                .filter(|n| n.kind() == K::ArgList)
                .take(1)
                .flat_map(|args| {
                    args.children()
                        .filter(|n| n.kind() == K::NamedArg)
                        .filter_map(|a| tokens(&a).find(|t| t.kind() == K::Ident))
                        .collect::<Vec<_>>()
                })
                .collect();
            let unknown: Vec<&SyntaxToken> = supplied
                .iter()
                .filter(|t| !params.iter().any(|p| p.eq_ignore_ascii_case(t.text())))
                .collect();
            let take = if params.is_empty() { 1 } else { unknown.len() };
            for t in unknown.into_iter().take(take) {
                let message = if params.is_empty() {
                    format!("\"{}\" has no parameters", s.name)
                } else {
                    format!("CDS parameter \"{}\" not found in \"{}\"", t.text(), s.name)
                };
                self.report(t, message);
            }
            if let Some(missing) = params
                .iter()
                .find(|p| !supplied.iter().any(|t| t.text().eq_ignore_ascii_case(p)))
            {
                let token = s.token.clone();
                self.report(&token, format!("CDS parameter \"{missing}\" of \"{}\" must be supplied", s.name));
            }
        }
    }
}

/// The annotation text as abaplint concatenates its tokens.
fn annotation_text(a: &SyntaxNode) -> String {
    a.text().to_string()
}

/// The text without white space, in upper case, `@<` as `@`.
fn normalized(a: &SyntaxNode) -> String {
    let n: String = compact(a).to_ascii_uppercase();
    match n.strip_prefix("@<") {
        Some(rest) => format!("@{rest}"),
        None => n,
    }
}

/// `[.{,]FLAG` in the normalized annotation.
fn has_flag(normalized: &str, flag: &str) -> bool {
    normalized
        .match_indices(flag)
        .any(|(i, _)| i > 0 && matches!(normalized.as_bytes()[i - 1], b'.' | b'{' | b','))
}

/// The values of `label : '…'`.
fn labels_in(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("label") {
        let mut i = from + pos + 5;
        from = from + pos + 5;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b':' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'\'' {
            continue;
        }
        i += 1;
        let mut value = String::new();
        let rest = &text[i..];
        let mut chars = rest.char_indices().peekable();
        let mut end = None;
        while let Some((j, c)) = chars.next() {
            if c == '\'' {
                if chars.peek().is_some_and(|(_, n)| *n == '\'') {
                    chars.next();
                    value.push('\'');
                    continue;
                }
                end = Some(j);
                break;
            }
            value.push(c);
        }
        if let Some(j) = end {
            out.push(value);
            from = i + j + 1;
        }
    }
    out
}

fn semantic_reference(annotations: &[String], quantity: bool) -> Option<String> {
    let (dotted, nested, key) = if quantity {
        ("SEMANTICS.QUANTITY", "SEMANTICS:{QUANTITY:{", "UNITOFMEASURE:'")
    } else {
        ("SEMANTICS.AMOUNT", "SEMANTICS:{AMOUNT:{", "CURRENCYCODE:'")
    };
    for a in annotations {
        let upper = a.to_ascii_uppercase();
        for prefix in [dotted, nested] {
            for (i, _) in upper.match_indices(prefix) {
                let mut j = i + prefix.len();
                if upper[j..].starts_with('.') {
                    j += 1;
                }
                if upper[j..].starts_with(key) {
                    let start = j + key.len();
                    if let Some(len) = a[start..].find('\'')
                        && len > 0
                    {
                        return Some(a[start..start + len].to_string());
                    }
                }
            }
        }
    }
    None
}

fn companion_annotation_present(annotations: &[String], quantity: bool) -> bool {
    let (a, b) = if quantity {
        ("@SEMANTICS.UNITOFMEASURE:TRUE", "@SEMANTICS:{UNITOFMEASURE:TRUE")
    } else {
        ("@SEMANTICS.CURRENCYCODE:TRUE", "@SEMANTICS:{CURRENCYCODE:TRUE")
    };
    annotations.iter().any(|x| {
        let u = x.to_ascii_uppercase();
        u.contains(a) || u.contains(b)
    })
}

impl CdsCheckSyntax {
    fn check_source_type(&self, cx: &mut Context<'_>) {
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.object(object).object_type != "DDLS" {
            return;
        }
        let text = cx.text();
        let Some(start) = text.find("<SOURCE_TYPE>") else { return };
        let value_start = start + "<SOURCE_TYPE>".len();
        let Some(len) = text[value_start..].find("</SOURCE_TYPE>") else { return };
        let source_type = text[value_start..value_start + len].trim().to_string();
        if !matches!(source_type.as_str(), "W" | "P" | "V") {
            return;
        }
        let Some((_, info)) = registry.files_of(object).find(|(_, i)| i.cds.is_some()) else { return };
        let Some(cds) = &info.cds else { return };
        let expected = match cds.kind {
            CdsKind::ViewEntity if !cds.writable => Some("W"),
            CdsKind::View if !cds.writable && info.cds_sql_view.is_some() => Some("V"),
            CdsKind::Projection => Some("P"),
            _ => None,
        };
        let Some(expected) = expected else { return };
        if expected == source_type {
            return;
        }
        let line = cx.file.lines.line_of(start as u32);
        let range = cx.file.lines.line_range(line);
        cx.report(
            Span::new(range.start as u32, range.end as u32),
            format!("SOURCE_TYPE \"{source_type}\" does not match DDL source, expected \"{expected}\""),
        );
    }
}

impl Rule for CdsCheckSyntax {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            files: true,
            ..Interests::NONE
        }
    }

    fn check_file(&self, cx: &mut Context<'_>) {
        if matches!(cx.file.source, Source::Xml) {
            self.check_source_type(cx);
            return;
        }
        let Source::Cds(parse, Dialect::Ddls) = cx.file.source else { return };
        if !parse.errors().is_empty() {
            return;
        }
        let file = parse.source_file();
        let Some(def) = file.definitions().next() else { return };
        let def = def.syntax().clone();
        let root = file.syntax().clone();
        let namespace = &cx.settings.error_namespace;
        let in_namespace = |n: &str| namespace.contains(n);
        let mut c = Checker {
            registry: cx.registry,
            ddic: Ddic::new(cx.registry, &in_namespace),
            out: Vec::new(),
        };
        let sources = c.sources(&def);
        c.relations(&def);
        c.types(&def);
        let is_projection = def.children().any(|n| n.kind() == K::ProjectionSource);
        if is_projection && !c.root_projection(&def) {
            c.transactional_projection(&def);
        }
        c.calculated_association_paths(&def);
        c.field_annotations(&def);
        c.labels(&root);
        c.view_entity_annotations(&root, &def);
        c.searchable(&root);
        c.reserved_names(&def);
        c.fields(&def, &sources);
        c.parameters(&def, &sources);
        let out = c.out;
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(CdsCheckSyntax);
