//! `unused_variables`: variables and constants nothing mentions.

use crate::unused::View;
use crate::util::{StreamItem, delete_part, statement_stream};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::TextSize;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile, Statement};
use kirigami_semantic::symbols::{DeclKind, Owner};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unused_variables",
    title: "Unused variables",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports variables, constants, field symbols and parameters that no statement \
                  reads or writes: local data of methods, forms and function modules, global \
                  data of programs, attributes and method parameters of classes. Parameters of \
                  event handlers are skipped. Objects with syntax errors are not checked. \
                  Declarations in includes are checked with their main programs. The fix \
                  removes an unused `DATA` statement.",
    bad_example: "DATA: BEGIN OF blah1,\n      test  TYPE string,\n      test2 TYPE string,\n    END OF blah1.",
    good_example: "DATA: BEGIN OF blah2 ##NEEDED,\n      test  TYPE string,\n      test2 TYPE string,\n    END OF blah2.",
    pragma: Some("NEEDED"),
    pseudo_comment: Some("EC NEEDED"),
    options: &[
        OptionDoc {
            name: "skip_names",
            description: "Names to skip, case-insensitive.",
        },
        OptionDoc {
            name: "skip_abstract",
            description: "Skip the parameters of abstract methods.",
        },
    ],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedVariables {
    pub skip_names: Vec<String>,
    pub skip_abstract: bool,
}

/// The statement (chain part) whose tokens contain the offset.
pub(crate) fn statement_at(file: &SourceFile, offset: u32) -> Option<Statement> {
    let token = file
        .syntax()
        .token_at_offset(TextSize::from(offset))
        .right_biased()?;
    token.parent_ancestors().find_map(Statement::cast)
}

/// `##NEEDED` on the statement, or `"#EC NEEDED` right after it.
pub(crate) fn suppressed(
    file: &SourceFile,
    stream: &std::cell::OnceCell<Vec<StreamItem>>,
    stmt: &Statement,
    pragma: &str,
    pseudo: &str,
) -> bool {
    if stmt
        .pragmas()
        .iter()
        .any(|p| p.text().eq_ignore_ascii_case(&format!("##{pragma}")))
    {
        return true;
    }
    let stream = stream.get_or_init(|| statement_stream(file.syntax()));
    let at = stream
        .iter()
        .position(|i| matches!(i, StreamItem::Statement(n) if n == stmt.syntax()));
    match at.and_then(|i| stream.get(i + 1)) {
        Some(StreamItem::Comment(c)) => c.text().contains(pseudo),
        _ => false,
    }
}

impl Rule for UnusedVariables {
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
        let functions = &info.symbols.functions;
        if info.symbols.decls.is_empty() && functions.is_empty() {
            return;
        }
        if cx
            .file
            .name
            .is_some_and(|n| n.object_type == "INTF")
        {
            return;
        }
        // abaplint checks includes only through a main program
        if cx.file.name.is_some_and(|n| n.object_type == "PROG")
            && registry.include_graph().mains(cx.file.id).is_empty()
        {
            return;
        }
        let view = View::new(registry, cx.file.id);
        if view.has_syntax_errors() {
            return;
        }
        let skip = |name: &str| self.skip_names.iter().any(|s| s.eq_ignore_ascii_case(name));
        let mut found: Vec<(Span, String, Option<Fix>)> = Vec::new();
        let stream = std::cell::OnceCell::new();
        for d in &info.symbols.decls {
            // the variables of `FOR` and `LET`: abaplint counts their
            // declaration as a write
            if matches!(d.kind, DeclKind::Type | DeclKind::Expression)
                || d.handler_parameter
                || skip(&d.name)
            {
                continue;
            }
            if self.skip_abstract && d.abstract_parameter {
                continue;
            }
            match &d.owner {
                // abaplint lists the parameters of a local interface's
                // methods but their RETURNING parameter
                Owner::Member {
                    method: Some(_),
                    interface: true,
                    ..
                } if d.returning => continue,
                Owner::Member {
                    class,
                    method: Some(m),
                    interface: false,
                } if !view.implements(class, m, false) => continue,
                _ => {}
            }
            if view.is_used(d) {
                continue;
            }
            let stmt = statement_at(file, d.span.start);
            if let Some(s) = &stmt
                && suppressed(file, &stream, s, "NEEDED", "EC NEEDED")
            {
                continue;
            }
            let fix = stmt
                .filter(|s| s.kind() == K::DataStmt && d.kind == DeclKind::Data)
                .filter(|s| {
                    !s.syntax()
                        .children()
                        .filter_map(Declaration::cast)
                        .any(|x| x.is_begin() || x.is_end())
                })
                .map(|s| Fix {
                    title: format!("Remove unused variable \"{}\"", d.name.to_lowercase()),
                    edits: vec![delete_part(cx.text(), &s)],
                    safe: false,
                });
            found.push((d.span, format!("Variable \"{}\" not used", d.name.to_lowercase()), fix));
        }
        // the parameters of function modules
        for (name, span) in functions {
            let Some(object) = registry.object_of(cx.file.id) else { continue };
            let Some(fm) = registry
                .files_of(object)
                .flat_map(|(_, i)| i.function_modules.iter())
                .find(|f| f.name.eq_ignore_ascii_case(name))
            else {
                continue;
            };
            if fm.global_parameters {
                continue;
            }
            let place = kirigami_semantic::symbols::Place {
                context: kirigami_semantic::symbols::Context::Program,
                procedure: Some(format!("FUNCTION {name}")),
            };
            // abaplint gives all parameters the position of the name after
            // `FUNCTION`: one finding for the first, if none is used
            let used = fm
                .parameters
                .iter()
                .any(|(p, _)| info.symbols.mentions(&place, &p.to_ascii_uppercase()));
            if let Some((p, _)) = fm.parameters.first()
                && !used
                && !skip(p)
            {
                found.push((*span, format!("Variable \"{}\" not used", p.to_lowercase()), None));
            }
        }
        found.sort_by_key(|(s, _, _)| s.start);
        for (span, message, fix) in found {
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(UnusedVariables);
