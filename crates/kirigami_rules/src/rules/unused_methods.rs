//! `unused_methods`: private and protected methods nothing calls.

use crate::rules::unused_variables::{statement_at, suppressed};
use crate::util::{delete_part, delete_statement, node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::info::Visibility;
use kirigami_semantic::types::Type;
use kirigami_semantic::{ObjectId, Registry};
use kirigami_semantic::symbols::opener_name;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "unused_methods",
    title: "Unused methods",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports private and protected methods that no statement of the object calls; \
                  for protected methods of a global class the global subclasses count as well. \
                  Not reported: methods `FOR TESTING`, `SETUP`, `TEARDOWN`, `CLASS_SETUP` and \
                  `CLASS_TEARDOWN` of test classes, constructors, event handlers, redefinitions, \
                  interfaces, includes and objects with syntax errors. The fix removes the \
                  definition and the implementation of a private method, or of a protected one \
                  when the class has no subclass.",
    bad_example: "CLASS lcl DEFINITION.\n  PRIVATE SECTION.\n    METHODS unused.\nENDCLASS.",
    good_example: "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\n    \
                   METHODS used.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD run.\n    used( ).\n  \
                   ENDMETHOD.\n  METHOD used.\n  ENDMETHOD.\nENDCLASS.",
    pragma: Some("CALLED"),
    pseudo_comment: Some("EC CALLED"),
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedMethods {}

/// The global classes whose superclass is `name`.
fn subclasses<'r>(registry: &'r Registry, name: &str) -> impl Iterator<Item = ObjectId> + 'r {
    let name = name.to_string();
    registry
        .objects()
        .iter()
        .enumerate()
        .filter(|(_, o)| o.object_type == "CLAS")
        .filter(move |(i, o)| {
            registry.files_of(*i).any(|(_, info)| {
                info.class(&o.name)
                    .is_some_and(|c| c.superclass.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&name)))
            })
        })
        .map(|(i, _)| i)
}

impl Rule for UnusedMethods {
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
        let info = registry.info(cx.file.id);
        if info.classes.is_empty() {
            return;
        }
        let Some(name) = cx.file.name else { return };
        if name.object_type == "INTF" {
            return;
        }
        if name.object_type == "PROG" && !registry.include_graph().mains(cx.file.id).contains(&cx.file.id) {
            return;
        }
        let Some(object) = registry.object_of(cx.file.id) else { return };
        if registry.files_of(object).any(|(_, i)| i.syntax_errors) {
            return;
        }
        let mut candidates = Vec::new();
        for class in &info.classes {
            for m in &class.methods {
                let upper = m.name.name.trim_start_matches('!').to_ascii_uppercase();
                if m.for_testing || m.redefinition || m.event_handler {
                    continue;
                }
                if class.for_testing && ["SETUP", "CLASS_SETUP", "TEARDOWN", "CLASS_TEARDOWN"].contains(&upper.as_str())
                {
                    continue;
                }
                if upper == "CONSTRUCTOR" || upper == "CLASS_CONSTRUCTOR" {
                    continue;
                }
                if matches!(m.visibility, Visibility::Private | Visibility::Protected) {
                    candidates.push((m, upper, class.name.name.to_ascii_uppercase()));
                }
            }
        }
        if candidates.is_empty() {
            return;
        }
        // the calls of other files; `x->m( )` there counts for any `m`
        let mut called: HashSet<&str> = HashSet::new();
        let mut receivers: HashSet<&str> = HashSet::new();
        for (f, i) in registry.files_of(object) {
            for c in &i.method_calls {
                match c.strip_prefix("->") {
                    Some(n) if f == cx.file.id => {
                        receivers.insert(n);
                    }
                    Some(n) => {
                        called.insert(n);
                    }
                    None => {
                        called.insert(c);
                    }
                }
            }
        }
        candidates.retain(|(_, n, _)| !called.contains(n.as_str()));
        // `x->m( )` in this file: the static type of `x` decides
        if candidates.iter().any(|(_, n, _)| receivers.contains(n.as_str())) {
            let used = with_file_typer(cx, file, |ft| {
                let mut used: Vec<(String, String)> = Vec::new();
                for path in file.syntax().descendants().filter(|n| n.kind() == K::PathExpr) {
                    let parts: Vec<_> = path.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
                    for (i, e) in parts.iter().enumerate().skip(2) {
                        let Some(t) = e.as_token() else { continue };
                        let name = t.text().trim_start_matches('!').to_ascii_uppercase();
                        if t.kind() != K::Ident
                            || parts[i - 1].as_token().is_none_or(|a| a.text() != "->")
                            || !candidates.iter().any(|(_, n, _)| *n == name)
                        {
                            continue;
                        }
                        match ft.path_prefix_type(&path, i - 1) {
                            Type::ObjectRef(c) => {
                                for l in ft.typer.lineage(&c) {
                                    used.push((name.clone(), l.name));
                                }
                            }
                            _ => used.push((name, String::new())),
                        }
                    }
                }
                used
            });
            candidates.retain(|(_, n, c)| !used.iter().any(|(un, uc)| un == n && (uc.is_empty() || uc == c)));
        }
        let global = registry.object(object);
        let mut has_subclass = false;
        if global.object_type == "CLAS" {
            let final_class = info.class(&global.name).is_some_and(|c| c.is_final);
            has_subclass = !final_class && subclasses(registry, &global.name).next().is_some();
            if candidates.iter().any(|(m, _, _)| m.visibility == Visibility::Protected) {
                // the subclasses, the sub-subclasses and so on
                let mut seen = HashSet::from([object]);
                let mut queue = vec![global.name.clone()];
                while let Some(c) = queue.pop() {
                    for sub in subclasses(registry, &c) {
                        if !seen.insert(sub) {
                            continue;
                        }
                        for (_, i) in registry.files_of(sub) {
                            called.extend(i.method_calls.iter().map(|c| c.trim_start_matches("->")));
                        }
                        queue.push(registry.object(sub).name.clone());
                    }
                }
                candidates.retain(|(_, n, _)| !called.contains(n.as_str()));
            }
        }
        let stream = std::cell::OnceCell::new();
        let mut found: Vec<(Span, String, Option<Fix>)> = Vec::new();
        for (m, upper, _) in candidates {
            let Some(stmt) = statement_at(file, m.name.span.start) else { continue };
            if suppressed(file, &stream, &stmt, "CALLED", "EC CALLED") {
                continue;
            }
            let fixable = m.visibility == Visibility::Private || !has_subclass;
            let implementation = fixable
                .then(|| {
                    file.syntax()
                        .descendants()
                        .filter(|n| n.kind() == K::MethodBlock)
                        .find(|n| opener_name(n).is_some_and(|o| o == upper))
                })
                .flatten();
            let fix = implementation.map(|block| Fix {
                title: "Remove unused method".to_string(),
                edits: vec![delete_part(cx.text(), &stmt), delete_statement(cx.text(), node_span(&block))],
                safe: false,
            });
            found.push((m.name.span, format!("Method \"{}\" not used", m.name.name), fix));
        }
        for (span, message, fix) in found {
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(UnusedMethods);
