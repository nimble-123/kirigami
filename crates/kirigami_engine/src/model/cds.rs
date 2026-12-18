//! Facts of the CDS family (FR-36): data definitions with their
//! annotations, data sources, associations and parameters; access controls
//! with their grants and classified conditions; the entities a service
//! exposes and the classes a behavior definition names.

use super::refs::{self, Reference, Target};
use super::{ObjectFacts, ObjectKey};
use abap_syntax::LineIndex;
use kirigami_parser::cds::ast::{AstNode, Definition, SourceFile};
use kirigami_parser::cds::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::Registry;
use serde::Serialize;
use std::collections::BTreeMap;

/// What a data definition defines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CdsFacts {
    /// The entity name as written.
    pub entity: Option<String>,
    /// `view_entity`, `view`, `projection_view`, `custom_entity`,
    /// `abstract_entity`, `table_function`, `hierarchy` or `extend`.
    pub kind: String,
    pub root: bool,
    /// `@AbapCatalog.sqlViewName`.
    pub sql_view: Option<String>,
    /// The header annotations, nested objects flattened to dotted keys,
    /// values as written.
    pub annotations: Vec<AnnotationFact>,
    pub sources: Vec<SourceFact>,
    pub associations: Vec<AssociationFact>,
    pub parameters: Vec<String>,
    /// `@AccessControl.authorizationCheck` without `#`: `CHECK`,
    /// `NOT_REQUIRED`, `PRIVILEGED_ONLY`, `NOT_ALLOWED`; `None` if not set.
    pub authorization_check: Option<String>,
    /// The access controls (`DCLS`) of the project that protect the entity.
    pub protected_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnnotationFact {
    pub key: String,
    pub value: Option<String>,
}

/// A data source: `from`, a join, a `projection on` or a `union` branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceFact {
    /// `from`, `projection`, `join` or `union`.
    pub role: String,
    /// For a join: `inner`, `left outer`, `right outer`, `cross`.
    pub join: Option<String>,
    pub name: String,
    pub alias: Option<String>,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssociationFact {
    pub name: Option<String>,
    pub composition: bool,
    /// `association to parent`.
    pub to_parent: bool,
    pub cardinality: Option<String>,
    pub target: Target,
}

/// What an access control defines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DclFacts {
    pub role: Option<String>,
    pub grants: Vec<Grant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Grant {
    /// The protected entity as written.
    pub entity: String,
    pub target: Target,
    /// The parts of the condition; `none` alone when there is no `where`.
    pub conditions: Vec<Condition>,
    /// `@AccessControl.authorizationCheck` of the protected entity, if it
    /// is a data definition of the project.
    pub authorization_check: Option<String>,
}

/// A classified part of an access condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Condition {
    /// `literal_true` (`true` or a comparison of two equal literals such
    /// as `1 = 1`), `literal_false` (two different literals), `where` (a
    /// comparison of fields), `aspect_pfcg_auth`, `inherit`, `projection`
    /// (inherits from the data source of the protected projection view, or
    /// a projection rule `as projection on`), `inherit_role` (the obsolete
    /// `inherit parent_role`) or `none`.
    pub kind: String,
    /// For `aspect_pfcg_auth`: the authorization objects, upper case.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub authorization_objects: Vec<String>,
    /// For `inherit` and `projection`: the entity (or `super`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    /// For `inherit_role`: the parent role as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

impl Condition {
    fn of(kind: &str) -> Condition {
        Condition {
            kind: kind.into(),
            authorization_objects: Vec::new(),
            entity: None,
            role: None,
        }
    }
}

fn tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn collapse(node: &SyntaxNode) -> String {
    let mut out = String::new();
    let mut prev: Option<K> = None;
    for t in tokens(node) {
        let tight = matches!(
            t.kind(),
            K::Dot | K::Comma | K::RParen | K::RBracket | K::Colon
        ) || matches!(prev, Some(K::Dot | K::LParen | K::LBracket | K::At))
            || prev.is_none();
        if !tight {
            out.push(' ');
        }
        out.push_str(t.text());
        prev = Some(t.kind());
    }
    out
}

fn name_text(node: &SyntaxNode) -> String {
    node.children()
        .find(|n| n.kind() == K::AnnotationName)
        .map(|n| tokens(&n).iter().map(|t| t.text()).collect::<String>())
        .unwrap_or_default()
}

fn flatten(prefix: &str, value: Option<SyntaxNode>, out: &mut Vec<AnnotationFact>) {
    match value {
        Some(v) if v.kind() == K::AnnotationObject => {
            for p in v.children().filter(|c| c.kind() == K::AnnotationProperty) {
                let key = format!("{prefix}.{}", name_text(&p));
                flatten(
                    &key,
                    p.children().find(|c| c.kind() != K::AnnotationName),
                    out,
                );
            }
        }
        Some(v) => out.push(AnnotationFact {
            key: prefix.to_string(),
            value: Some(collapse(&v)),
        }),
        None => out.push(AnnotationFact {
            key: prefix.to_string(),
            value: None,
        }),
    }
}

fn annotations(file: &SourceFile) -> Vec<AnnotationFact> {
    let mut out = Vec::new();
    for a in file.annotations() {
        flatten(&a.name(), a.value(), &mut out);
    }
    out
}

fn annotation_value(list: &[AnnotationFact], key: &str) -> Option<String> {
    list.iter()
        .find(|a| a.key.eq_ignore_ascii_case(key))
        .and_then(|a| a.value.clone())
}

fn first_ident(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident)
}

fn alias_of(node: &SyntaxNode) -> Option<String> {
    let a = node.children().find(|n| n.kind() == K::Alias)?;
    tokens(&a)
        .into_iter()
        .rfind(|t| t.kind() == K::Ident)
        .map(|t| t.text().to_string())
}

fn offset(node: &SyntaxNode) -> u32 {
    node.text_range().start().into()
}

fn kind_of(def: &Definition) -> &'static str {
    match def.kind() {
        K::ViewEntityDef
            if def
                .syntax()
                .children()
                .any(|n| n.kind() == K::ProjectionSource) =>
        {
            "projection_view"
        }
        K::ViewEntityDef => "view_entity",
        K::ViewDef => "view",
        K::CustomEntityDef => "custom_entity",
        K::AbstractEntityDef => "abstract_entity",
        K::TableFunctionDef => "table_function",
        K::HierarchyDef => "hierarchy",
        K::ExtendDef => "extend",
        _ => "other",
    }
}

/// The facts and the references of a data definition.
pub fn ddls(
    registry: &Registry,
    id: usize,
    file: &SourceFile,
    lines: &LineIndex<'_>,
) -> Option<(CdsFacts, Vec<Reference>)> {
    let def = file.definitions().next()?;
    let mut refs_out = Vec::new();
    let annotations = annotations(file);
    let mut sources = Vec::new();
    let node = def.syntax().clone();
    for c in node.children() {
        let (role, join) = match c.kind() {
            K::SelectSource => ("from", None),
            K::ProjectionSource => ("projection", None),
            K::JoinClause => {
                let words: Vec<String> = c
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| t.kind() == K::Keyword)
                    .map(|t| t.text().to_ascii_lowercase())
                    .take_while(|w| w != "join")
                    .collect();
                let join = if words.is_empty() {
                    "inner".to_string()
                } else {
                    words.join(" ")
                };
                ("join", Some(join))
            }
            _ => continue,
        };
        let Some(ds) = c.children().find(|n| n.kind() == K::DataSource) else {
            continue;
        };
        let Some(name) = first_ident(&ds) else {
            continue;
        };
        let target = refs::data_source(registry, name.text());
        refs_out.extend(refs::cds_reference(
            registry,
            id,
            lines,
            offset(&ds),
            target.clone(),
            "cds_source",
        ));
        sources.push(SourceFact {
            role: role.to_string(),
            join,
            name: name.text().to_string(),
            alias: alias_of(&ds),
            target,
        });
    }
    // union branches are not structured: `union [all] select from x`
    for u in node.children().filter(|n| n.kind() == K::UnionClause) {
        let ts = tokens(&u);
        if let Some(i) = ts
            .iter()
            .position(|t| t.text().eq_ignore_ascii_case("from"))
            && let Some(name) = ts.get(i + 1)
        {
            let target = refs::data_source(registry, name.text());
            let start: u32 = name.text_range().start().into();
            refs_out.extend(refs::cds_reference(
                registry,
                id,
                lines,
                start,
                target.clone(),
                "cds_source",
            ));
            sources.push(SourceFact {
                role: "union".into(),
                join: None,
                name: name.text().to_string(),
                alias: None,
                target,
            });
        }
    }
    let mut associations = Vec::new();
    for a in def.associations() {
        let Some(t) = a.target() else { continue };
        let to_parent = tokens(a.syntax())
            .iter()
            .any(|t| t.text().eq_ignore_ascii_case("parent"));
        let target = refs::data_source(registry, &t);
        refs_out.extend(refs::cds_reference(
            registry,
            id,
            lines,
            offset(a.syntax()),
            target.clone(),
            "cds_association",
        ));
        associations.push(AssociationFact {
            name: a.name(),
            composition: a.is_composition(),
            to_parent,
            cardinality: a.cardinality(),
            target,
        });
    }
    let parameters = node
        .children()
        .filter(|n| n.kind() == K::ParamList)
        .flat_map(|p| {
            p.children()
                .filter(|c| c.kind() == K::Param)
                .collect::<Vec<_>>()
        })
        .filter_map(|p| first_ident(&p).map(|t| t.text().to_string()))
        .collect();
    let authorization_check = annotation_value(&annotations, "AccessControl.authorizationCheck")
        .map(|v| v.trim_start_matches('#').to_ascii_uppercase());
    let sql_view = annotation_value(&annotations, "AbapCatalog.sqlViewName")
        .map(|v| v.trim_matches('\'').to_string());
    Some((
        CdsFacts {
            entity: def.name(),
            kind: kind_of(&def).to_string(),
            root: def.is_root(),
            sql_view,
            annotations,
            sources,
            associations,
            parameters,
            authorization_check,
            protected_by: Vec::new(),
        },
        refs_out,
    ))
}

/// Classifies the condition tokens of a grant (comments are trivia and
/// never count): the condition is split at `and` and `or`, and each part
/// is classified on its own.
fn classify(conds: &[SyntaxToken]) -> Vec<Condition> {
    let mut out: Vec<Condition> = Vec::new();
    let add = |c: Condition, out: &mut Vec<Condition>| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    for part in
        conds.split(|t| t.text().eq_ignore_ascii_case("and") || t.text().eq_ignore_ascii_case("or"))
    {
        let words: Vec<String> = part
            .iter()
            .filter(|t| !matches!(t.kind(), K::LParen | K::RParen))
            .map(|t| t.text().to_ascii_lowercase())
            .collect();
        let at = |w: &str| words.iter().position(|x| x == w);
        if let Some(i) = at("pfcg_auth").filter(|i| *i > 0 && words[i - 1] == "aspect") {
            // `aspect pfcg_auth ( S_OBJ, FIELD, … )`: the object comes first
            let objects = part
                .iter()
                .filter(|t| !matches!(t.kind(), K::LParen | K::RParen))
                .nth(i + 1)
                .map(|t| vec![t.text().to_ascii_uppercase()])
                .unwrap_or_default();
            add(
                Condition {
                    kind: "aspect_pfcg_auth".into(),
                    authorization_objects: objects,
                    entity: None,
                    role: None,
                },
                &mut out,
            );
        } else if let Some(i) =
            at("inheriting").filter(|i| words.get(i + 1).map(String::as_str) == Some("conditions"))
        {
            // `inheriting conditions from entity X` or `… from super`
            let plain: Vec<&SyntaxToken> = part
                .iter()
                .filter(|t| !matches!(t.kind(), K::LParen | K::RParen))
                .collect();
            let entity = match words.get(i + 3).map(String::as_str) {
                Some("entity") => plain.get(i + 4).map(|t| t.text().to_string()),
                Some("super") => Some("super".to_string()),
                _ => None,
            };
            add(
                Condition {
                    kind: "inherit".into(),
                    authorization_objects: Vec::new(),
                    entity,
                    role: None,
                },
                &mut out,
            );
        } else if words.first().map(String::as_str) == Some("inherit") {
            // the older `inherit role for grant select on entity`
            let plain: Vec<&SyntaxToken> = part
                .iter()
                .filter(|t| !matches!(t.kind(), K::LParen | K::RParen))
                .collect();
            add(
                Condition {
                    kind: "inherit".into(),
                    authorization_objects: Vec::new(),
                    entity: at("on")
                        .and_then(|i| plain.get(i + 1))
                        .map(|t| t.text().to_string()),
                    role: None,
                },
                &mut out,
            );
        } else if words == ["true"] {
            add(Condition::of("literal_true"), &mut out);
        } else if words == ["false"] {
            add(Condition::of("literal_false"), &mut out);
        } else if let Some(kind) = constant_comparison(part) {
            add(Condition::of(kind), &mut out);
        } else if words.iter().any(|w| w != "not") {
            add(
                Condition {
                    kind: "where".into(),
                    authorization_objects: Vec::new(),
                    entity: None,
                    role: None,
                },
                &mut out,
            );
        }
    }
    out
}

/// A comparison of two literals (`1 = 1`, `'a' <> 'b'`): always true or
/// always false.
fn constant_comparison(part: &[SyntaxToken]) -> Option<&'static str> {
    let plain: Vec<&SyntaxToken> = part
        .iter()
        .filter(|t| !matches!(t.kind(), K::LParen | K::RParen))
        .collect();
    let literal = |t: &SyntaxToken| matches!(t.kind(), K::Number | K::String);
    let (left, right) = (plain.first()?, plain.last()?);
    if plain.len() < 3 || !literal(left) || !literal(right) {
        return None;
    }
    let op: String = plain[1..plain.len() - 1].iter().map(|t| t.text()).collect();
    let equal = left.text() == right.text();
    let truth = match op.as_str() {
        "=" => equal,
        "<>" | "!=" => !equal,
        _ => return None,
    };
    Some(if truth {
        "literal_true"
    } else {
        "literal_false"
    })
}

/// The facts and references of an access control.
pub fn dcl(
    registry: &Registry,
    id: usize,
    file: &SourceFile,
    lines: &LineIndex<'_>,
) -> Option<(DclFacts, Vec<Reference>)> {
    let def = file.definitions().find(|d| d.kind() == K::RoleDef)?;
    let mut grants = Vec::new();
    let mut references = Vec::new();
    for stmt in def.statements() {
        let ts = tokens(stmt.syntax());
        let words: Vec<String> = ts.iter().map(|t| t.text().to_ascii_lowercase()).collect();
        let word = |i: usize| words.get(i).map(String::as_str);
        // `grant select on …`, or the old `inherit parent_role for grant select on …`
        let (start, mut parent) = match word(0) {
            Some("grant") => (0, None),
            Some("inherit") if word(2) == Some("for") && word(3) == Some("grant") => (3, ts.get(1)),
            _ => continue,
        };
        let Some(on) = words[start..]
            .iter()
            .position(|w| w == "on")
            .map(|i| i + start)
        else {
            continue;
        };
        let Some(entity) = ts.get(on + 1) else {
            continue;
        };
        let target = refs::data_source(registry, entity.text());
        references.extend(refs::cds_reference(
            registry,
            id,
            lines,
            entity.text_range().start().into(),
            target.clone(),
            "protects",
        ));
        let end = if ts.last().is_some_and(|t| t.kind() == K::Semicolon) {
            ts.len() - 1
        } else {
            ts.len()
        };
        let after = on + 2;
        let conditions = if word(after) == Some("as")
            && word(after + 1) == Some("projection")
            && word(after + 2) == Some("on")
        {
            // a projection rule: the conditions of the base entity apply
            vec![Condition {
                entity: ts.get(after + 3).map(|t| t.text().to_string()),
                ..Condition::of("projection")
            }]
        } else {
            let mut conditions = Vec::new();
            // `grant select on e inherit parent_role [and|or cond]` (obsolete)
            let mut rest = None;
            if word(after) == Some("inherit") {
                parent = ts.get(after + 1);
                if matches!(word(after + 2), Some("and" | "or")) {
                    rest = Some(after + 3);
                }
            }
            if let Some(r) = parent {
                conditions.push(Condition {
                    role: Some(r.text().to_string()),
                    ..Condition::of("inherit_role")
                });
            }
            match words[after.min(words.len())..]
                .iter()
                .position(|w| w == "where")
                .map(|i| i + after + 1)
                .or(rest)
            {
                Some(from) if from < end => conditions.extend(classify(&ts[from..end])),
                _ => {}
            }
            if conditions.is_empty() {
                conditions.push(Condition::of("none"));
            }
            conditions
        };
        grants.push(Grant {
            entity: entity.text().to_string(),
            target,
            conditions,
            authorization_check: None,
        });
    }
    Some((
        DclFacts {
            role: def.name(),
            grants,
        },
        references,
    ))
}

/// The entities a service definition exposes.
pub fn srvd(
    registry: &Registry,
    id: usize,
    file: &SourceFile,
    lines: &LineIndex<'_>,
) -> Vec<Reference> {
    let mut out = Vec::new();
    for def in file.definitions() {
        for stmt in def.statements() {
            let ts = tokens(stmt.syntax());
            if ts
                .first()
                .is_some_and(|t| t.text().eq_ignore_ascii_case("expose"))
                && let Some(e) = ts.get(1)
            {
                out.extend(refs::cds_reference(
                    registry,
                    id,
                    lines,
                    e.text_range().start().into(),
                    refs::data_source(registry, e.text()),
                    "exposes",
                ));
            }
        }
    }
    out
}

/// The classes a behavior definition implements its behavior in, and the
/// entities it defines behavior for.
pub fn bdef(
    registry: &Registry,
    id: usize,
    file: &SourceFile,
    lines: &LineIndex<'_>,
) -> Vec<Reference> {
    let mut out = Vec::new();
    let ts = tokens(file.syntax());
    for (i, w) in ts.windows(4).enumerate() {
        if w[0].text().eq_ignore_ascii_case("implementation")
            && w[1].text().eq_ignore_ascii_case("in")
            && w[2].text().eq_ignore_ascii_case("class")
        {
            let name = w[3].text();
            let object = registry.find("CLAS", name);
            out.extend(refs::cds_reference(
                registry,
                id,
                lines,
                ts[i + 3].text_range().start().into(),
                refs::target(registry, "class", name, object),
                "behavior_implementation",
            ));
        }
    }
    for def in file.definitions() {
        if let Some(n) = def.syntax().children().find(|n| n.kind() == K::Name)
            && let Some(name) = def.name()
        {
            out.extend(refs::cds_reference(
                registry,
                id,
                lines,
                offset(&n),
                refs::data_source(registry, name.trim()),
                "behavior_for",
            ));
        }
    }
    out
}

/// Fills in what data definitions and access controls say about each
/// other: the roles that protect an entity, the check a protected entity
/// asks for, and inheritance from the source of a projection view.
pub fn link_access_control(objects: &mut BTreeMap<ObjectKey, ObjectFacts>) {
    let mut by_entity: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for o in objects.values() {
        if let Some(c) = &o.cds
            && let Some(e) = &c.entity
        {
            let projection_source = c
                .sources
                .iter()
                .find(|s| s.role == "projection")
                .map(|s| s.name.to_ascii_uppercase());
            by_entity.insert(
                e.to_ascii_uppercase(),
                (c.authorization_check.clone(), projection_source),
            );
        }
    }
    let mut protected: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for o in objects.values_mut() {
        let Some(d) = &mut o.dcl else { continue };
        for g in &mut d.grants {
            let key = g.entity.to_ascii_uppercase();
            if let Some((check, projection)) = by_entity.get(&key) {
                g.authorization_check.clone_from(check);
                for c in &mut g.conditions {
                    if c.kind == "inherit"
                        && c.entity.as_ref().map(|e| e.to_ascii_uppercase()) == *projection
                        && projection.is_some()
                    {
                        c.kind = "projection".into();
                    }
                }
            }
            protected.entry(key).or_default().push(o.name.clone());
        }
    }
    for o in objects.values_mut() {
        if let Some(c) = &mut o.cds
            && let Some(e) = &c.entity
            && let Some(roles) = protected.get(&e.to_ascii_uppercase())
        {
            let mut roles = roles.clone();
            roles.sort();
            roles.dedup();
            c.protected_by = roles;
        }
    }
}
