//! References between objects (FR-36): inheritance, calls, database
//! access, RFC, transactions, programs, CDS sources.
//!
//! Every reference names its target and how it was resolved: `project`
//! (an object of the project), `dependency` (an object of a dependency) or
//! `external` (not in the run, such as SAP standard objects). A target
//! that cannot be resolved is kept as `external`, never dropped; a target
//! that is only known at runtime is `dynamic`.

use super::ObjectKey;
use super::statements::Pos;
use crate::config::Config;
use abap_syntax::{LineIndex, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::AstNode as _;
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_parser::span_of;
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::symbols::Context as PlaceContext;
use kirigami_semantic::types::Type;
use kirigami_semantic::typing::Typer;
use kirigami_semantic::{ObjectId, Registry};
use serde::Serialize;
use std::collections::HashMap;

/// One reference.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Reference {
    /// The file, relative to the root.
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub from: Source,
    pub to: Target,
    /// `inherits`, `implements`, `uses_type`, `uses_static`, `calls_static`,
    /// `calls_instance`, `calls_function`, `calls_form`, `rfc`, `creates`,
    /// `submit`, `call_transaction`, `db_read`, `db_write`, `cds_source`,
    /// `cds_association`, `exposes`, `behavior_for`,
    /// `behavior_implementation`, `protects` or `metadata`.
    pub edge: String,
    /// The target is only known at runtime; `to.name` is then what the
    /// source names (a variable).
    pub dynamic: bool,
    /// Database access: with a `WHERE` condition.
    #[serde(rename = "where", skip_serializing_if = "Option::is_none")]
    pub with_where: Option<bool>,
    /// Database read: `SELECT *`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub star: Option<bool>,
    /// Database access inside a `LOOP`, `DO`, `WHILE` or `SELECT` loop of
    /// its procedure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_loop: Option<bool>,
    /// Database read: `FOR ALL ENTRIES`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_all_entries: Option<bool>,
    /// RFC: the destination as written in a literal, `NONE` without
    /// `DESTINATION`, or `dynamic`; [`Reference::destination_dynamic`]
    /// tells a destination literally called `DYNAMIC` apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    /// RFC: the destination is only known at runtime (a variable or
    /// `IN GROUP`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_dynamic: Option<bool>,
    /// RFC with a dynamic destination: the operand as written, upper case
    /// (`IV_DEST`, `IN GROUP DEFAULT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_operand: Option<String>,
}

/// Where a reference is: object and procedure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub object_type: String,
    pub name: String,
    /// The procedure ID (`ZCL_A=>RUN`, `FORM F`, `FUNCTION Z_FM`).
    pub procedure: Option<String>,
}

/// What a reference names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Target {
    /// `class`, `interface`, `local_class`, `function`, `table`, `view`,
    /// `cds`, `program`, `transaction`, `role` or `unknown`.
    pub kind: String,
    /// In upper case.
    pub name: String,
    /// The method of a call, in upper case.
    pub member: Option<String>,
    /// The object of the target, if it is in the run.
    pub object: Option<ObjectKey>,
    /// `project`, `dependency`, `external` or `dynamic`.
    pub resolved: String,
    /// From the release catalog, for external targets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub successor: Option<String>,
}

/// Lookups shared by all files.
#[derive(Debug, Default)]
pub struct Index {
    /// Function module name (upper case) to its function group.
    functions: HashMap<String, ObjectId>,
    /// The project's objects by name.
    names: HashMap<String, Vec<ObjectId>>,
}

impl Index {
    pub fn new(registry: &Registry) -> Index {
        let mut functions = HashMap::new();
        for (oid, o) in registry.objects().iter().enumerate() {
            if o.object_type != "FUGR" {
                continue;
            }
            for (_, info) in registry.files_of(oid) {
                for f in &info.function_modules {
                    functions.insert(f.name.to_ascii_uppercase(), oid);
                }
            }
        }
        let mut names: HashMap<String, Vec<ObjectId>> = HashMap::new();
        for (oid, o) in registry.objects().iter().enumerate() {
            if !o.dependency && o.object_type != "DEVC" {
                names.entry(o.name.clone()).or_default().push(oid);
            }
        }
        Index { functions, names }
    }
}

/// The objects the metadata (`*.xml`) of an object names in element
/// values: the class of an HTTP handler, a BAdI implementation, the
/// service definition of a binding, the domain of a data element.
pub fn metadata(
    registry: &Registry,
    index: &Index,
    id: usize,
    text: &str,
    lines: &LineIndex<'_>,
) -> Vec<Reference> {
    let Some(own) = registry.object_of(id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rest = text;
    let mut base = 0usize;
    while let Some(gt) = rest.find('>') {
        let after = &rest[gt + 1..];
        let Some(lt) = after.find('<') else { break };
        let value = after[..lt].trim();
        let start = base + gt + 1 + (after[..lt].len() - after[..lt].trim_start().len());
        if (2..=40).contains(&value.len())
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'/')
        {
            let upper = value.to_ascii_uppercase();
            for &o in index.names.get(&upper).into_iter().flatten() {
                if o != own && seen.insert(o) {
                    let obj = registry.object(o);
                    let kind = obj.object_type.to_ascii_lowercase();
                    out.extend(cds_reference(
                        registry,
                        id,
                        lines,
                        start as u32,
                        target(registry, &kind, &upper, Some(o)),
                        "metadata",
                    ));
                }
            }
        }
        base += gt + 1 + lt;
        rest = &text[base..];
    }
    out
}

/// The target of an object found in the registry, or an external one.
pub fn target(registry: &Registry, kind: &str, name: &str, object: Option<ObjectId>) -> Target {
    let (object, resolved) = match object {
        Some(o) => {
            let obj = registry.object(o);
            (
                Some(super::key_of(obj)),
                if obj.dependency {
                    "dependency"
                } else {
                    "project"
                },
            )
        }
        None => (None, "external"),
    };
    Target {
        kind: kind.to_string(),
        name: name.to_ascii_uppercase(),
        member: None,
        object,
        resolved: resolved.to_string(),
        release_state: None,
        successor: None,
    }
}

/// A target only known at runtime.
pub fn dynamic_target(kind: &str, written: &str) -> Target {
    Target {
        kind: kind.to_string(),
        name: written.to_ascii_uppercase(),
        member: None,
        object: None,
        resolved: "dynamic".to_string(),
        release_state: None,
        successor: None,
    }
}

/// A table, view or data definition by name.
pub fn data_source(registry: &Registry, name: &str) -> Target {
    if let Some(o) = registry.find("TABL", name) {
        return target(registry, "table", name, Some(o));
    }
    if let Some(o) = registry.find("VIEW", name) {
        return target(registry, "view", name, Some(o));
    }
    if let Some((o, _)) = registry.find_cds(name) {
        return target(registry, "cds", name, Some(o));
    }
    target(registry, "table", name, None)
}

struct Walker<'a, 'r> {
    registry: &'r Registry,
    index: &'a Index,
    ft: FileTyper<'a, 'r>,
    lines: &'a LineIndex<'a>,
    map: &'a dyn Fn(Span) -> Span,
    from: ObjectKey,
    /// The object of the file.
    object: Option<ObjectId>,
    out: Vec<Reference>,
    /// Statements on internal tables that write to the database.
    db_writes: Vec<SyntaxNode>,
}

fn significant(node: &SyntaxNode) -> Vec<NodeOrToken<SyntaxNode, SyntaxToken>> {
    node.children_with_tokens()
        .filter(|e| match e {
            NodeOrToken::Node(_) => true,
            NodeOrToken::Token(t) => !t.kind().is_trivia() && t.kind() != K::Pragma,
        })
        .collect()
}

fn keyword_seq(node: &SyntaxNode, words: &[&str]) -> bool {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == K::Keyword)
        .collect();
    tokens.windows(words.len()).any(|w| {
        w.iter()
            .zip(words)
            .all(|(t, word)| t.text().eq_ignore_ascii_case(word))
    })
}

/// The text of a character literal without its quotes, upper case.
fn literal(node: &SyntaxNode) -> Option<String> {
    if node.kind() != K::Literal {
        return None;
    }
    let t = node.first_token()?;
    if !matches!(t.kind(), K::CharLiteral | K::StringLiteral) {
        return None;
    }
    let text = t.text();
    Some(
        text[1..text.len().saturating_sub(1).max(1)]
            .trim()
            .to_ascii_uppercase(),
    )
}

fn dynamic_text(node: &SyntaxNode) -> String {
    node.text()
        .to_string()
        .trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace())
        .to_string()
}

impl Walker<'_, '_> {
    fn push(&mut self, at: &SyntaxNode, to: Target, edge: &str) -> &mut Reference {
        let span = (self.map)(span_of(kirigami_parser::abap::ast::trimmed_range(at)));
        let p = self.lines.position(span.start);
        let place = place_of(at);
        let procedure = place
            .procedure
            .map(|proc| match (&place.context, proc.split_once(' ')) {
                (_, Some(("FORM", _))) | (_, Some(("FUNCTION", _))) => proc,
                (PlaceContext::Class(c), _) => format!("{c}=>{proc}"),
                (_, _) => proc,
            });
        let dynamic = to.resolved == "dynamic";
        self.out.push(Reference {
            file: String::new(),
            line: p.line,
            column: p.column,
            from: Source {
                object_type: self.from.object_type.clone(),
                name: self.from.name.clone(),
                procedure,
            },
            to,
            edge: edge.to_string(),
            dynamic,
            with_where: None,
            star: None,
            in_loop: None,
            for_all_entries: None,
            destination: None,
            destination_dynamic: None,
            destination_operand: None,
        });
        self.out.last_mut().expect("just pushed")
    }

    /// A class or interface: global, local to the file's program, or
    /// external.
    fn class_target(&self, name: &str) -> Target {
        if let Some(o) = self.registry.find("CLAS", name) {
            return target(self.registry, "class", name, Some(o));
        }
        if let Some(o) = self.registry.find("INTF", name) {
            return target(self.registry, "interface", name, Some(o));
        }
        if let Some(c) = self.ft.typer.class(name) {
            let kind = if c.interface {
                "local_interface"
            } else {
                "local_class"
            };
            return target(self.registry, kind, name, self.object);
        }
        target(self.registry, "class", name, None)
    }

    /// The class of `TYPE REF TO x` for a variable whose class is not in
    /// the run.
    fn external_ref(&self, variable: &str, at: &SyntaxNode) -> Option<String> {
        if let Type::ObjectRef(c) = self.ft.variable(variable, at) {
            return Some(c.to_string());
        }
        let decl = self
            .ft
            .local_decl(&variable.to_ascii_uppercase(), &place_of(at))?;
        match &decl.typing {
            Some(kirigami_semantic::typeref::TypeRef::RefTo(inner)) => match inner.as_ref() {
                kirigami_semantic::typeref::TypeRef::Type { name, .. }
                    if !name.contains(['=', '-', '~']) =>
                {
                    Some(name.clone())
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn method_target(&self, class: &str, method: &str) -> Target {
        let (owner, method) = match self.ft.typer.method_def(class, method) {
            Some((owner, def)) => (owner, def.name.name.to_ascii_uppercase()),
            None => (class.to_ascii_uppercase(), method.to_ascii_uppercase()),
        };
        let mut t = self.class_target(&owner);
        t.member = Some(method);
        t
    }

    fn walk(&mut self, root: &SyntaxNode) {
        for node in root.descendants() {
            match node.kind() {
                K::PathExpr => self.path(&node),
                K::CallMethodStmt => self.call_method(&node),
                K::CallFunctionStmt => self.call_function(&node),
                K::CallTransactionStmt => self.transaction(&node),
                K::LeaveStmt if keyword_seq(&node, &["TO", "TRANSACTION"]) => {
                    self.transaction(&node)
                }
                K::SubmitStmt => self.submit(&node),
                K::SqlSelect => self.select(&node),
                K::InsertDatabaseStmt
                | K::UpdateDatabaseStmt
                | K::ModifyDatabaseStmt
                | K::DeleteDatabaseStmt => self.write(&node),
                K::ModifyInternalStmt | K::DeleteInternalStmt => self.ambiguous_write(&node),
                K::CreateObjectStmt => self.create_object(&node),
                K::ConstructorExpr => self.new_expr(&node),
                K::ClassDefinitionStmt => self.class_head(&node),
                K::InterfacesStmt => self.interfaces(&node),
                K::PerformStmt => self.perform(&node),
                K::TypeName => self.type_name(&node),
                _ => {}
            }
        }
    }

    /// `PERFORM f`, `PERFORM f IN PROGRAM p`, `PERFORM (f) IN PROGRAM (p)`.
    fn perform(&mut self, node: &SyntaxNode) {
        let elements = significant(node);
        let Some(form) = elements.get(1) else { return };
        let program = elements.iter().enumerate().find_map(|(i, e)| match e {
            NodeOrToken::Token(t) if t.text().eq_ignore_ascii_case("PROGRAM") => {
                elements.get(i + 1).cloned()
            }
            _ => None,
        });
        let mut t = match (&program, form) {
            (Some(NodeOrToken::Node(p)), _) => dynamic_target("program", &dynamic_text(p)),
            (_, NodeOrToken::Node(f)) => dynamic_target("form", &dynamic_text(f)),
            (Some(NodeOrToken::Token(p)), _) => {
                let object = self.registry.find("PROG", p.text());
                target(self.registry, "program", p.text(), object)
            }
            (None, NodeOrToken::Token(_)) => {
                let mut t = target(self.registry, "program", &self.from.name, self.object);
                t.kind = "form".into();
                t
            }
        };
        if let NodeOrToken::Token(f) = form
            && t.resolved != "dynamic"
        {
            t.member = Some(f.text().to_ascii_uppercase());
        }
        self.push(node, t, "calls_form");
    }

    /// A type that names an object of the run (`TYPE REF TO zcl_a`,
    /// `TYPE zcl_a=>ty`, `TYPE ztable`); types outside the run are left
    /// out, there are too many of them.
    fn type_name(&mut self, node: &SyntaxNode) {
        let text = node.text().to_string();
        let name = text
            .split(['=', '~', '-'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if name.is_empty() || name == "#" {
            return;
        }
        // SQL sources are database access, not types
        if node
            .parent()
            .is_some_and(|p| matches!(p.kind(), K::SqlSource | K::SqlJoin))
            || node.ancestors().any(|a| {
                matches!(
                    a.kind(),
                    K::InsertDatabaseStmt
                        | K::UpdateDatabaseStmt
                        | K::ModifyDatabaseStmt
                        | K::DeleteDatabaseStmt
                        | K::CreateObjectStmt
                )
            })
            || node
                .parent()
                .is_some_and(|p| p.kind() == K::ConstructorExpr)
        {
            return;
        }
        for (ty, kind) in [
            ("CLAS", "class"),
            ("INTF", "interface"),
            ("TABL", "table"),
            ("VIEW", "view"),
            ("DTEL", "data_element"),
            ("TTYP", "table_type"),
            ("TYPE", "type_pool"),
        ] {
            if let Some(o) = self.registry.find(ty, &name) {
                if Some(o) == self.object {
                    return;
                }
                let t = target(self.registry, kind, &name, Some(o));
                self.push(node, t, "uses_type");
                return;
            }
        }
        if let Some((o, _)) = self.registry.find_cds(&name)
            && Some(o) != self.object
        {
            let t = target(self.registry, "cds", &name, Some(o));
            self.push(node, t, "uses_type");
        }
    }

    fn class_head(&mut self, node: &SyntaxNode) {
        let tokens: Vec<SyntaxToken> = node
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia())
            .collect();
        for w in tokens.windows(3) {
            if w[0].text().eq_ignore_ascii_case("INHERITING")
                && w[1].text().eq_ignore_ascii_case("FROM")
            {
                let t = self.class_target(w[2].text());
                self.push(node, t, "inherits");
            }
        }
    }

    fn interfaces(&mut self, node: &SyntaxNode) {
        // inside a class or interface definition
        let Some(name) = kirigami_parser::abap::ast::Statement::cast(node.clone()).and_then(|s| {
            s.tokens()
                .into_iter()
                .skip(1)
                .find(|t| t.kind() == K::Ident)
        }) else {
            return;
        };
        let t = self.class_target(name.text());
        self.push(node, t, "implements");
    }

    /// A static member access `zif_a=>c_max` or `zcl_a=>gv_count` (a
    /// constant or static attribute) of a class or interface of the run;
    /// like types, members of objects outside the run are left out.
    fn static_member(&mut self, path: &SyntaxNode) {
        let elements = significant(path);
        let (
            Some(NodeOrToken::Token(name)),
            Some(NodeOrToken::Token(sel)),
            Some(NodeOrToken::Token(member)),
        ) = (elements.first(), elements.get(1), elements.get(2))
        else {
            return;
        };
        if name.kind() != K::Ident || sel.text() != "=>" || member.kind() != K::Ident {
            return;
        }
        for (ty, kind) in [("CLAS", "class"), ("INTF", "interface")] {
            if let Some(o) = self.registry.find(ty, name.text()) {
                if Some(o) == self.object {
                    return;
                }
                let mut t = target(self.registry, kind, name.text(), Some(o));
                t.member = Some(member.text().to_ascii_uppercase());
                self.push(path, t, "uses_static");
                return;
            }
        }
    }

    /// A method call `m( )`, `x->m( )`, `x=>m( )`.
    fn path(&mut self, path: &SyntaxNode) {
        let Some(args) = path.children().find(|n| n.kind() == K::ArgList) else {
            self.static_member(path);
            return;
        };
        let elements = significant(path);
        let selector = elements.iter().find_map(|e| match e {
            NodeOrToken::Token(t) if t.kind() == K::Selector => Some(t.text().to_string()),
            _ => None,
        });
        if elements
            .iter()
            .take_while(|e| !matches!(e, NodeOrToken::Node(n) if n == &args))
            .any(|e| matches!(e, NodeOrToken::Node(n) if n.kind() == K::Dynamic))
        {
            let t = dynamic_target("class", &path.text().to_string());
            self.push(path, t, edge_of(selector.as_deref()));
            return;
        }
        if let Some((class, method)) = kirigami_rules::calls::called_method(&self.ft, path, &args) {
            let bare = selector.is_none();
            if bare
                && self.ft.typer.method_def(&class, &method).is_none()
                && kirigami_semantic::builtin::is_function(&method)
            {
                return;
            }
            let t = self.method_target(&class, &method);
            let edge = if selector.as_deref() == Some("=>") {
                "calls_static"
            } else {
                "calls_instance"
            };
            self.push(path, t, edge);
            return;
        }
        // `a->b->c( )`: the type of what is before the last selector
        let n = elements
            .iter()
            .position(|e| matches!(e, NodeOrToken::Node(x) if x == &args))
            .unwrap_or(elements.len());
        if n >= 3
            && let NodeOrToken::Token(m) = &elements[n - 1]
            && m.kind() == K::Ident
            && let NodeOrToken::Token(sel) = &elements[n - 2]
            && sel.text() == "->"
            && let Type::ObjectRef(c) = self.ft.path_prefix_type(path, n - 2)
        {
            let t = self.method_target(&c, m.text());
            self.push(path, t, "calls_instance");
            return;
        }
        // `ref->m( )` on a reference to a class outside the run
        if n == 3
            && let (NodeOrToken::Token(v), NodeOrToken::Token(sel), NodeOrToken::Token(m)) =
                (&elements[0], &elements[1], &elements[2])
            && sel.text() == "->"
            && let Some(class) = self.external_ref(v.text(), path)
        {
            let mut t = target(self.registry, "class", &class, None);
            t.member = Some(m.text().to_ascii_uppercase());
            self.push(path, t, "calls_instance");
            return;
        }
        if selector.is_some() && path.parent().is_some_and(|p| p.kind() == K::CallStmt) {
            // a call on something the typing does not resolve
            let text = path.text().to_string();
            let name = text.split('(').next().unwrap_or("").trim().to_string();
            let mut t = target(self.registry, "unknown", &name, None);
            if let Some((_, m)) = name.rsplit_once(['>', '~']) {
                t.member = Some(m.to_ascii_uppercase());
            }
            self.push(path, t, edge_of(selector.as_deref()));
        }
    }

    /// `CALL METHOD x->m`, `CALL METHOD (c)=>(m)`.
    fn call_method(&mut self, node: &SyntaxNode) {
        let Some(path) = node.children().find(|n| n.kind() == K::PathExpr) else {
            return;
        };
        if path.children().any(|n| n.kind() == K::ArgList) {
            return; // handled as a path
        }
        let elements = significant(&path);
        let selector = elements.iter().find_map(|e| match e {
            NodeOrToken::Token(t) if t.kind() == K::Selector => Some(t.text().to_string()),
            _ => None,
        });
        if elements
            .iter()
            .any(|e| matches!(e, NodeOrToken::Node(n) if n.kind() == K::Dynamic))
        {
            let t = dynamic_target("class", &path.text().to_string());
            self.push(node, t, edge_of(selector.as_deref()));
            return;
        }
        let tokens: Vec<&SyntaxToken> = elements
            .iter()
            .filter_map(|e| match e {
                NodeOrToken::Token(t) => Some(t),
                NodeOrToken::Node(_) => None,
            })
            .collect();
        let current = || match &place_of(node).context {
            PlaceContext::Class(c) => Some(c.to_string()),
            _ => None,
        };
        let resolved = match tokens.as_slice() {
            [m] => current().map(|c| (c, m.text().to_string(), "calls_instance")),
            [v, s, m] if s.text() == "->" => {
                if v.text().eq_ignore_ascii_case("ME") {
                    current().map(|c| (c, m.text().to_string(), "calls_instance"))
                } else {
                    self.external_ref(v.text(), &path)
                        .map(|c| (c, m.text().to_string(), "calls_instance"))
                }
            }
            [c, s, m] if s.text() == "=>" => {
                Some((c.text().to_string(), m.text().to_string(), "calls_static"))
            }
            _ => None,
        };
        match resolved {
            Some((c, m, edge)) => {
                let t = self.method_target(&c, &m);
                self.push(node, t, edge);
            }
            None => {
                let text = path.text().to_string();
                let mut t = target(self.registry, "unknown", &text, None);
                if let Some((_, m)) = text.rsplit_once(['>', '~']) {
                    t.member = Some(m.to_ascii_uppercase());
                }
                self.push(node, t, edge_of(selector.as_deref()));
            }
        }
    }

    fn call_function(&mut self, node: &SyntaxNode) {
        let elements = significant(node);
        let Some(NodeOrToken::Node(name)) = elements.get(2) else {
            return;
        };
        let mut t = match literal(name) {
            Some(n) => {
                let object = self.index.functions.get(&n).copied();
                target(self.registry, "function", &n, object)
            }
            None => dynamic_target("function", &dynamic_text(name)),
        };
        // the destination: (literal, operand of a dynamic one)
        let destination = elements.iter().enumerate().find_map(|(i, e)| match e {
            NodeOrToken::Token(k)
                if k.kind() == K::Keyword && k.text().eq_ignore_ascii_case("DESTINATION") =>
            {
                Some(match elements.get(i + 1) {
                    Some(NodeOrToken::Token(x)) if x.text().eq_ignore_ascii_case("IN") => {
                        let group: Vec<String> = elements[i + 1..]
                            .iter()
                            .take(3)
                            .map(|e| match e {
                                NodeOrToken::Token(t) => t.text().to_string(),
                                NodeOrToken::Node(n) => n.text().to_string(),
                            })
                            .collect();
                        (None, Some(group.join(" ").trim().to_ascii_uppercase()))
                    }
                    Some(NodeOrToken::Node(n)) => match literal(n) {
                        Some(l) => (Some(l), None),
                        None => (None, Some(n.text().to_string().trim().to_ascii_uppercase())),
                    },
                    _ => (None, None),
                })
            }
            _ => None,
        });
        let rfc = destination.is_some()
            || keyword_seq(node, &["STARTING", "NEW", "TASK"])
            || keyword_seq(node, &["IN", "BACKGROUND", "TASK"])
            || keyword_seq(node, &["IN", "BACKGROUND", "UNIT"]);
        if t.resolved == "dynamic" {
            t.kind = "function".into();
        }
        let r = self.push(node, t, if rfc { "rfc" } else { "calls_function" });
        if rfc {
            let (name, dynamic, operand) = match destination {
                Some((Some(l), _)) => (l, false, None),
                Some((None, operand)) => ("dynamic".to_string(), true, operand),
                None => ("NONE".to_string(), false, None),
            };
            r.destination_dynamic = Some(dynamic);
            r.destination = Some(name);
            r.destination_operand = operand;
        }
    }

    fn transaction(&mut self, node: &SyntaxNode) {
        let name = node
            .children()
            .find(|n| matches!(n.kind(), K::Literal | K::PathExpr | K::Dynamic));
        let Some(name) = name else { return };
        let t = match literal(&name) {
            Some(n) => {
                let object = self.registry.find("TRAN", &n);
                target(self.registry, "transaction", &n, object)
            }
            None => dynamic_target("transaction", &dynamic_text(&name)),
        };
        self.push(node, t, "call_transaction");
    }

    fn submit(&mut self, node: &SyntaxNode) {
        let elements = significant(node);
        let t = match elements.get(1) {
            Some(NodeOrToken::Token(t)) if t.kind() == K::Ident => {
                let object = self.registry.find("PROG", t.text());
                target(self.registry, "program", t.text(), object)
            }
            Some(NodeOrToken::Node(n)) => dynamic_target("program", &dynamic_text(n)),
            _ => return,
        };
        self.push(node, t, "submit");
    }

    fn sources(&self, node: &SyntaxNode, out: &mut Vec<(SyntaxNode, Target)>) {
        for c in node.children() {
            match c.kind() {
                K::TypeName => {
                    let name = c.text().to_string();
                    out.push((c.clone(), data_source(self.registry, name.trim())));
                }
                K::Dynamic => out.push((c.clone(), dynamic_target("table", &dynamic_text(&c)))),
                K::SqlJoin | K::SqlSource => self.sources(&c, out),
                _ => {}
            }
        }
    }

    fn in_loop(node: &SyntaxNode, own: Option<&SyntaxNode>) -> bool {
        node.ancestors()
            .take_while(|a| !matches!(a.kind(), K::MethodBlock | K::FormBlock | K::FunctionBlock))
            .filter(|a| Some(a) != own)
            .any(|a| {
                matches!(
                    a.kind(),
                    K::LoopBlock | K::DoBlock | K::WhileBlock | K::SelectBlock
                )
            })
    }

    fn select(&mut self, select: &SyntaxNode) {
        let mut found = Vec::new();
        for c in select.children().filter(|c| c.kind() == K::SqlSource) {
            self.sources(&c, &mut found);
        }
        let with_where = select.children_with_tokens().any(|e| {
            e.as_token()
                .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("WHERE"))
        });
        let star = select
            .children()
            .find(|c| c.kind() == K::SqlFieldList)
            .is_some_and(|f| {
                f.children_with_tokens()
                    .any(|e| e.as_token().is_some_and(|t| t.text() == "*"))
            });
        let fae = keyword_seq(select, &["FOR", "ALL", "ENTRIES"]);
        // a SELECT loop's own block does not count
        let own = select
            .parent()
            .filter(|p| p.kind() == K::SelectStmt)
            .and_then(|s| s.parent())
            .filter(|b| b.kind() == K::SelectBlock);
        let in_loop = Self::in_loop(select, own.as_ref());
        for (at, t) in found {
            let r = self.push(&at, t, "db_read");
            r.with_where = Some(with_where);
            r.star = Some(star);
            r.in_loop = Some(in_loop);
            r.for_all_entries = Some(fae);
        }
    }

    fn write(&mut self, node: &SyntaxNode) {
        let mut found = Vec::new();
        self.sources(node, &mut found);
        if found.is_empty() {
            // `INSERT dbtab FROM wa` without a source node
            if let Some(NodeOrToken::Token(t)) = significant(node)
                .get(1)
                .filter(|e| matches!(e, NodeOrToken::Token(t) if t.kind() == K::Ident))
            {
                found.push((node.clone(), data_source(self.registry, t.text())));
            }
        }
        let with_where = node.children_with_tokens().any(|e| {
            e.as_token()
                .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("WHERE"))
        });
        let in_loop = Self::in_loop(node, None);
        for (at, t) in found {
            let r = self.push(&at, t, "db_write");
            r.with_where = Some(with_where);
            r.in_loop = Some(in_loop);
        }
    }

    /// `MODIFY x FROM wa` and `DELETE x FROM wa` without `@` read as
    /// statements on internal tables; they write to the database table `x`
    /// when no data object of that name is declared.
    fn ambiguous_write(&mut self, node: &SyntaxNode) {
        let elements = significant(node);
        let [
            _,
            NodeOrToken::Node(name),
            NodeOrToken::Token(from),
            NodeOrToken::Node(source),
            rest @ ..,
        ] = elements.as_slice()
        else {
            return;
        };
        if !from.text().eq_ignore_ascii_case("FROM")
            || source.kind() == K::Literal
            || !rest
                .iter()
                .all(|e| matches!(e, NodeOrToken::Token(t) if t.kind() == K::Period))
        {
            return;
        }
        // a plain name: no component, no field symbol, no dereference
        let mut tokens = name
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !t.kind().is_trivia());
        let (Some(ident), None) = (tokens.next(), tokens.next()) else {
            return;
        };
        let text = ident.text();
        if name.kind() != K::PathExpr || ident.kind() != K::Ident || text.starts_with('<') {
            return;
        }
        // as in ABAP, a data object of that name makes it an internal table
        if self.ft.is_data_object(text, node) {
            return;
        }
        self.db_writes.push(node.clone());
        let in_loop = Self::in_loop(node, None);
        let r = self.push(name, data_source(self.registry, text), "db_write");
        r.with_where = Some(false);
        r.in_loop = Some(in_loop);
    }

    fn create_object(&mut self, node: &SyntaxNode) {
        let elements = significant(node);
        let typed = elements.iter().position(|e| {
            matches!(e, NodeOrToken::Token(t) if t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("TYPE"))
        });
        let t = match typed.and_then(|i| elements.get(i + 1)) {
            Some(NodeOrToken::Node(n)) if n.kind() == K::Dynamic => {
                dynamic_target("class", &dynamic_text(n))
            }
            Some(NodeOrToken::Node(n)) => self.class_target(n.text().to_string().trim()),
            Some(NodeOrToken::Token(t)) => self.class_target(t.text()),
            None => {
                let Some(NodeOrToken::Node(var)) = elements.get(2) else {
                    return;
                };
                match self.ft.type_of(var) {
                    Type::ObjectRef(c) => self.class_target(&c),
                    _ => return,
                }
            }
        };
        self.push(node, t, "creates");
    }

    fn new_expr(&mut self, node: &SyntaxNode) {
        let mut tokens = node
            .children_with_tokens()
            .filter(|e| !e.kind().is_trivia());
        let Some(NodeOrToken::Token(k)) = tokens.next() else {
            return;
        };
        if !k.text().eq_ignore_ascii_case("NEW") {
            return;
        }
        let t = match tokens.next() {
            Some(NodeOrToken::Node(n)) if n.kind() == K::TypeName => {
                let name = n.text().to_string();
                if name.trim() == "#" {
                    match self.ft.type_of(node) {
                        Type::ObjectRef(c) => self.class_target(&c),
                        _ => return,
                    }
                } else {
                    self.class_target(name.trim())
                }
            }
            Some(NodeOrToken::Node(n)) if n.kind() == K::Dynamic => {
                dynamic_target("class", &dynamic_text(&n))
            }
            _ => return,
        };
        // NEW for data types is not an instantiation of a class
        if t.kind == "class" && t.resolved == "external" && !looks_like_class(&t.name) {
            return;
        }
        self.push(node, t, "creates");
    }
}

/// External names after `NEW` may be data types; only class-like names
/// (`CL_`, `ZCL_`, namespaced `/X/CL_`) count.
fn looks_like_class(name: &str) -> bool {
    let n = name.rsplit('/').next().unwrap_or(name);
    let n = n.trim_start_matches(['Z', 'Y']);
    n.starts_with("CL_") || n.starts_with("CX_") || n.contains("_CL_")
}

fn edge_of(selector: Option<&str>) -> &'static str {
    if selector == Some("=>") {
        "calls_static"
    } else {
        "calls_instance"
    }
}

/// The references of an ABAP file.
pub fn abap(
    config: &Config,
    registry: &Registry,
    index: &Index,
    id: usize,
    root: &SyntaxNode,
    lines: &LineIndex<'_>,
    map: &dyn Fn(Span) -> Span,
) -> (Vec<Reference>, Vec<SyntaxNode>) {
    let Some(object) = registry.object_of(id) else {
        return (Vec::new(), Vec::new());
    };
    let settings = &config.settings;
    let typer = Typer::new(registry, id, move |n: &str| {
        settings.error_namespace.contains(n)
    });
    let ft = FileTyper::new(&typer, id, root.clone());
    let mut w = Walker {
        registry,
        index,
        ft,
        lines,
        map,
        from: super::key_of(registry.object(object)),
        object: Some(object),
        out: Vec::new(),
        db_writes: Vec::new(),
    };
    w.walk(root);
    let db_writes = w.db_writes;
    let mut out = w.out;
    out.sort();
    out.dedup();
    // one `uses_type` or `uses_static` per procedure and target, at its
    // first use
    let mut seen = std::collections::HashSet::new();
    out.retain(|r| {
        !matches!(r.edge.as_str(), "uses_type" | "uses_static")
            || seen.insert((r.edge.clone(), r.from.procedure.clone(), r.to.clone()))
    });
    (out, db_writes)
}

/// A reference from a CDS source.
pub fn cds_reference(
    registry: &Registry,
    id: usize,
    lines: &LineIndex<'_>,
    offset: u32,
    to: Target,
    edge: &str,
) -> Option<Reference> {
    let object = registry.object(registry.object_of(id)?);
    let p: Pos = super::facts::pos(lines, offset);
    Some(Reference {
        file: String::new(),
        line: p.line,
        column: p.column,
        from: Source {
            object_type: object.object_type.clone(),
            name: object.name.clone(),
            procedure: None,
        },
        dynamic: false,
        to,
        edge: edge.to_string(),
        with_where: None,
        star: None,
        in_loop: None,
        for_all_entries: None,
        destination: None,
        destination_dynamic: None,
        destination_operand: None,
    })
}
