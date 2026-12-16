//! `unused_types`: type definitions nothing mentions.

use crate::rules::unused_variables::{statement_at, suppressed};
use crate::unused::View;
use crate::util::delete_part;
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::SourceFile;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_semantic::symbols::DeclKind;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unused_types",
    title: "Unused types",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `TYPES` definitions that no statement mentions: local types of \
                  procedures, global types of programs, types of classes and interfaces. \
                  Objects with syntax errors are not checked. The fix removes the definition \
                  unless it is a structure.",
    bad_example: "TYPES ty_unused TYPE string.",
    good_example: "TYPES ty_used TYPE string.\nDATA used TYPE ty_used.",
    pragma: Some("NEEDED"),
    pseudo_comment: Some("EC NEEDED"),
    options: &[OptionDoc {
        name: "skip_names",
        description: "Names to skip, case-insensitive.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedTypes {
    pub skip_names: Vec<String>,
}

impl Rule for UnusedTypes {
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
        if !info.symbols.decls.iter().any(|d| d.kind == DeclKind::Type) {
            return;
        }
        // an include is checked as part of no object
        if cx.file.name.is_some_and(|n| n.object_type == "PROG")
            && !registry.include_graph().mains(cx.file.id).contains(&cx.file.id)
        {
            return;
        }
        let view = View::new(registry, cx.file.id);
        if view.has_syntax_errors() {
            return;
        }
        let stream = std::cell::OnceCell::new();
        let type_pool = cx.file.name.is_some_and(|n| n.object_type == "TYPE");
        let mut found: Vec<(Span, String, Option<Fix>)> = Vec::new();
        for d in info.symbols.decls.iter().filter(|d| d.kind == DeclKind::Type) {
            if self.skip_names.iter().any(|s| s.eq_ignore_ascii_case(&d.name)) || view.is_used_in(d, type_pool) {
                continue;
            }
            let Some(stmt) = statement_at(file, d.span.start) else { continue };
            if suppressed(file, &stream, &stmt, "NEEDED", "EC NEEDED") {
                continue;
            }
            let structure = crate::util::concat_upper(&stmt).contains("BEGIN OF");
            let fix = (!structure && stmt.kind() == K::TypesStmt).then(|| Fix {
                title: "Remove unused type".to_string(),
                edits: vec![delete_part(cx.text(), &stmt)],
                safe: false,
            });
            let name = &cx.text()[d.span.start as usize..d.span.end as usize];
            found.push((d.span, format!("Type \"{}\" not used", name.trim_start_matches('!')), fix));
        }
        for (span, message, fix) in found {
            match fix {
                Some(f) => cx.report_with_fix(span, message, f),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(UnusedTypes);
