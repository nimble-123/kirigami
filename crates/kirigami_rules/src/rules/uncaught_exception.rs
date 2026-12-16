//! `uncaught_exception`: a class-based exception that is neither caught
//! nor declared with `RAISING`.

use crate::util::{statement_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxNode};
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::info::{MethodDef, raising_classes};
use kirigami_semantic::symbols::{Context as Scope, find_class, opener_name};
use kirigami_semantic::types::Type;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static EXCEPTION_NAME: std::sync::LazyLock<Regex> =
    std::sync::LazyLock::new(|| Regex::new(r"(?i)^(.?cx_.*|/.+/cx_.*)$").expect("valid"));

static META: Meta = Meta {
    id: "uncaught_exception",
    title: "Uncaught Exception",
    group: Group::Syntax,
    tags: &[],
    severity: Severity::Error,
    description: "Reports class-based exceptions that a method or form raises (`RAISE EXCEPTION`, \
                  calls of methods and constructors with `RAISING`) without catching them in \
                  `TRY … CATCH` or declaring them with `RAISING`; superclasses of exception \
                  classes count. Exceptions of `CX_DYNAMIC_CHECK` and `CX_NO_CHECK` are not \
                  reported unless the options ask for it. Code outside methods and forms, \
                  interfaces and program includes are not checked; calls that start a \
                  statement are not checked either.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "report_dynamic",
            description: "Also report subclasses of CX_DYNAMIC_CHECK (default false).",
        },
        OptionDoc {
            name: "report_no_check",
            description: "Also report subclasses of CX_NO_CHECK (default false).",
        },
    ],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UncaughtException {
    pub report_dynamic: bool,
    pub report_no_check: bool,
}

struct Walk<'a, 't, 'r> {
    rule: &'a UncaughtException,
    ft: &'a FileTyper<'t, 'r>,
    /// exception class (upper case) to its superclass, global and local
    supers: HashMap<String, Option<String>>,
    sinked: Option<Vec<String>>,
    out: Vec<(Span, String)>,
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect()
}

fn text_upper(n: &SyntaxNode) -> String {
    n.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia())
        .map(|t| t.text().to_ascii_uppercase())
        .collect()
}

impl Walk<'_, '_, '_> {
    fn is_sinked(&self, name: &str, depth: usize) -> bool {
        let Some(sinked) = &self.sinked else { return true };
        let upper = name.to_ascii_uppercase();
        if upper == "CX_DYNAMIC_CHECK" && !self.rule.report_dynamic {
            return true;
        }
        if upper == "CX_NO_CHECK" && !self.rule.report_no_check {
            return true;
        }
        if sinked.iter().any(|s| s.eq_ignore_ascii_case(&upper)) {
            return true;
        }
        if depth > 20 {
            return false;
        }
        match self.supers.get(&upper) {
            Some(Some(s)) => self.is_sinked(s, depth + 1),
            _ => false,
        }
    }

    fn check(&mut self, name: Option<String>, stmt: &Statement) {
        let Some(name) = name else { return };
        if !self.is_sinked(&name, 0) {
            self.out.push((statement_span(stmt), format!("Uncaught exception {name}")));
        }
    }

    fn walk(&mut self, node: &SyntaxNode) {
        match node.kind() {
            K::ClassDefinitionBlock | K::InterfaceBlock => {}
            K::TryBlock => {
                let previous = self.sinked.clone();
                if let Some(s) = &mut self.sinked {
                    for c in node.children().filter(|c| c.kind() == K::CatchClause) {
                        if let Some(stmt) = c.children().find(|x| x.kind() == K::CatchStmt) {
                            for t in stmt.children().filter(|x| x.kind() == K::TypeName) {
                                s.push(t.text().to_string().trim().to_string());
                            }
                        }
                    }
                }
                for c in node.children() {
                    match c.kind() {
                        K::Body => self.walk(&c),
                        K::CatchClause | K::CleanupClause => {
                            self.sinked = previous.clone();
                            for x in c.children() {
                                self.walk(&x);
                            }
                        }
                        _ => {}
                    }
                }
                self.sinked = previous;
            }
            K::MethodBlock => {
                self.sinked = Some(self.method_raising(node));
                for c in node.children() {
                    self.walk(&c);
                }
                self.sinked = None;
            }
            K::FormBlock => {
                self.sinked = Some(
                    node.children()
                        .find(|c| c.kind() == K::FormStmt)
                        .map(|f| raising_classes(&f))
                        .unwrap_or_default(),
                );
                for c in node.children() {
                    self.walk(&c);
                }
                self.sinked = None;
            }
            K::MethodStmt | K::EndMethodStmt | K::FormStmt | K::EndFormStmt => {}
            K::RaiseExceptionStmt => {
                let Some(stmt) = Statement::cast(node.clone()) else { return };
                let name = self.raised(node);
                self.check(name, &stmt);
            }
            k if k.is_statement() => {
                if let Some(stmt) = Statement::cast(node.clone()) {
                    self.calls(&stmt);
                }
            }
            _ => {
                for c in node.children() {
                    self.walk(&c);
                }
            }
        }
    }

    /// The `RAISING` of the method a `METHOD … ENDMETHOD` implements.
    fn method_raising(&self, block: &SyntaxNode) -> Vec<String> {
        let Some(name) = opener_name(block) else { return Vec::new() };
        let Scope::Class(class) = place_of(block).context else {
            return Vec::new();
        };
        let typer = self.ft.typer;
        let own = |class: &str, method: &str| -> Option<MethodDef> {
            let c = typer.class(class)?;
            c.files.iter().find_map(|f| {
                let info = typer.registry.info(*f);
                info.class(&c.name)
                    .map(|d| &d.methods)
                    .or_else(|| info.interface(&c.name).map(|i| &i.methods))
                    .and_then(|ms| ms.iter().find(|m| m.name.is(method)).cloned())
            })
        };
        // a redefinition raises what the method of the superclass raises
        let def = match name.split_once('~') {
            Some((intf, m)) => own(intf, m),
            None => own(&class, &name)
                .filter(|d| !d.redefinition)
                .or_else(|| typer.method_def(&class, &name).map(|(_, m)| m)),
        };
        def.map(|d| d.raising).unwrap_or_default()
    }

    /// The exception class of `RAISE EXCEPTION`.
    fn raised(&self, node: &SyntaxNode) -> Option<String> {
        let parts = significant(node);
        let words: Vec<String> = parts
            .iter()
            .take(3)
            .filter_map(|e| e.as_token())
            .map(|t| t.text().to_ascii_uppercase())
            .collect();
        if words.get(2).is_some_and(|w| w == "TYPE") {
            return node.children().find(|c| c.kind() == K::TypeName).map(|t| {
                t.children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .find(|x| !x.kind().is_trivia())
                    .map(|x| x.text().to_ascii_uppercase())
                    .unwrap_or_default()
            });
        }
        let operand = node.children().next()?;
        if operand.kind() == K::ConstructorExpr {
            let t = operand.children().find(|c| c.kind() == K::TypeName)?;
            let first = t
                .children_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .find(|x| !x.kind().is_trivia())?;
            return Some(first.text().to_ascii_uppercase());
        }
        // `RAISE EXCEPTION lx`: the static type of the variable
        if operand.kind() == K::PathExpr && significant(&operand).len() == 1 {
            return match self.ft.type_of(&operand) {
                Type::ObjectRef(c) => Some(c.to_ascii_uppercase()),
                Type::Void(v) => Some(v.to_ascii_uppercase()),
                _ => None,
            };
        }
        None
    }

    /// The methods and constructors a statement calls, after its first
    /// token.
    fn calls(&mut self, stmt: &Statement) {
        let node = stmt.syntax();
        let start = statement_span(stmt).start;
        let mut raising: Vec<String> = Vec::new();
        let call_method = node.kind() == K::CallMethodStmt;
        for n in node.descendants() {
            match n.kind() {
                K::PathExpr => {
                    let parts = significant(&n);
                    for (i, e) in parts.iter().enumerate() {
                        let NodeOrToken::Token(name) = e else { continue };
                        if name.kind() != K::Ident {
                            continue;
                        }
                        let args = matches!(parts.get(i + 1), Some(NodeOrToken::Node(a)) if a.kind() == K::ArgList);
                        let last_of_call_method = call_method
                            && n.parent().as_ref() == Some(node)
                            && i + 1 == parts.len();
                        if !args && !last_of_call_method {
                            continue;
                        }
                        if u32::from(name.text_range().start()) <= start {
                            continue;
                        }
                        if let Some(def) = self.resolve_call(&n, &parts, i) {
                            raising.extend(def.raising);
                        }
                    }
                }
                K::ConstructorExpr => {
                    let parts = significant(&n);
                    let is_new = parts
                        .first()
                        .and_then(|e| e.as_token())
                        .is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"));
                    if !is_new {
                        continue;
                    }
                    let Some(class) = n.children().find(|c| c.kind() == K::TypeName).map(|t| text_upper(&t)) else {
                        continue;
                    };
                    // `target = NEW #( … )`: the class of the target
                    let class = if class == "#" {
                        let target = n
                            .parent()
                            .filter(|p| p.kind() == K::AssignmentStmt)
                            .and_then(|p| p.children().next())
                            .filter(|t| t.kind() == K::PathExpr);
                        match target.map(|t| self.ft.type_of(&t)) {
                            Some(Type::ObjectRef(c)) => c.to_string(),
                            _ => continue,
                        }
                    } else {
                        class
                    };
                    if let Some((_, def)) = self.ft.typer.method_def(&class, "CONSTRUCTOR") {
                        raising.extend(def.raising);
                    }
                }
                _ => {}
            }
        }
        if node.kind() == K::CreateObjectStmt {
            let class = match node.children().find(|c| c.kind() == K::TypeName) {
                Some(t) => Some(text_upper(&t)),
                None => node.children().find(|c| c.kind() == K::PathExpr).and_then(|p| match self.ft.type_of(&p) {
                    Type::ObjectRef(c) => Some(c.to_string()),
                    _ => None,
                }),
            };
            if let Some(class) = class
                && let Some((_, def)) = self.ft.typer.method_def(&class, "CONSTRUCTOR")
            {
                raising.extend(def.raising);
            }
        }
        for name in raising {
            self.check(Some(name), stmt);
        }
    }

    fn resolve_call(&self, path: &SyntaxNode, parts: &[SyntaxElement], i: usize) -> Option<MethodDef> {
        let typer = self.ft.typer;
        let mut method = parts[i].as_token()?.text().to_ascii_uppercase();
        let mut j = i;
        if j >= 2
            && let (Some(NodeOrToken::Token(tilde)), Some(NodeOrToken::Token(intf))) = (parts.get(j - 1), parts.get(j - 2))
            && tilde.text() == "~"
            && intf.kind() == K::Ident
        {
            method = format!("{}~{method}", intf.text().to_ascii_uppercase());
            j -= 2;
        }
        if j == 0 {
            return match place_of(path).context {
                Scope::Class(c) => typer.method_def(&c, &method).map(|(_, m)| m),
                _ => None,
            };
        }
        match parts.get(j - 1)?.as_token()?.text() {
            "->" => match self.ft.path_prefix_type(path, j - 1) {
                Type::ObjectRef(c) => typer.method_def(&c, &method).map(|(_, m)| m),
                _ => None,
            },
            "=>" if j == 2 => {
                let class = parts.first()?.as_token()?.text().to_ascii_uppercase();
                typer.method_def(&class, &method).map(|(_, m)| m)
            }
            _ => None,
        }
    }
}

impl Rule for UncaughtException {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        let registry = cx.registry;
        let Some(name) = cx.file.name else { return };
        if name.object_type == "INTF" {
            return;
        }
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.files_of(object).any(|(_, i)| i.metadata && i.program_include) {
            return;
        }
        if registry.info(cx.file.id).syntax_errors {
            return;
        }
        // exception classes with their superclasses
        let mut supers: HashMap<String, Option<String>> = HashMap::new();
        let re = &*EXCEPTION_NAME;
        for (i, o) in registry.objects().iter().enumerate() {
            if o.object_type != "CLAS" {
                continue;
            }
            let Some(def) = find_class(registry, &[], &o.name) else { continue };
            if is_exception(registry, def, re) {
                supers.insert(o.name.to_ascii_uppercase(), def.superclass.as_ref().map(|s| s.to_ascii_uppercase()));
            }
            let _ = i;
        }
        for (_, info) in registry.files_of(object) {
            for c in &info.classes {
                if let Some(s) = &c.superclass {
                    supers.insert(c.name.name.to_ascii_uppercase(), Some(s.to_ascii_uppercase()));
                }
            }
        }
        let out = with_file_typer(cx, file, |ft| {
            let mut w = Walk {
                rule: self,
                ft,
                supers,
                sinked: None,
                out: Vec::new(),
            };
            for c in file.syntax().children() {
                w.walk(&c);
            }
            w.out
        });
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

fn is_exception(registry: &kirigami_semantic::Registry, def: &kirigami_semantic::info::ClassDef, re: &Regex) -> bool {
    if def.name.is("CX_ROOT") {
        return true;
    }
    let Some(mut s) = def.superclass.clone() else { return false };
    for _ in 0..10 {
        match find_class(registry, &[], &s).and_then(|d| d.superclass.clone()) {
            Some(next) => s = next,
            None => break,
        }
    }
    re.is_match(&s)
}

declare_rule!(UncaughtException);
