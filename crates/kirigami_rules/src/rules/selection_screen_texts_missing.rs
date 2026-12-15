//! `selection_screen_texts_missing`: parameters and select-options without
//! a selection text.

use crate::util::{concat_upper, token_span};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::{FileId, ObjectId, Registry};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "selection_screen_texts_missing",
    title: "Selection screen texts missing",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Parameters and select-options of a program need selection texts. Left out \
                  are those inside `SELECTION-SCREEN BEGIN OF LINE` and those with \
                  `NO-DISPLAY`. Includes are checked against the texts of each program that \
                  includes them; the message then names the program's file.",
    bad_example: "",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectionScreenTextsMissing {}

fn is_include(registry: &Registry, object: ObjectId) -> bool {
    registry.files_of(object).any(|(_, i)| i.metadata && i.program_include)
}

/// The main source of a program object.
fn prog_main(registry: &Registry, file: FileId) -> Option<ObjectId> {
    let name = registry.name_of(file)?;
    if name.object_type != "PROG" || !name.is_main() || !name.language.is_abap() {
        return None;
    }
    registry.object_of(file)
}

impl Rule for SelectionScreenTextsMissing {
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
        let Some(object) = prog_main(registry, cx.file.id) else { return };
        // the programs whose selection screen the file is part of
        let mut tops: Vec<(ObjectId, Option<String>)> = Vec::new();
        if !is_include(registry, object) {
            tops.push((object, None));
        }
        let graph = registry.include_graph();
        let mut seen = HashSet::from([cx.file.id]);
        let mut stack = vec![cx.file.id];
        while let Some(f) = stack.pop() {
            for &up in graph.includers(f) {
                let Some(o) = prog_main(registry, up) else { continue };
                if !seen.insert(up) {
                    continue;
                }
                stack.push(up);
                if !is_include(registry, o) {
                    let name = registry.object(o).name.to_lowercase().replace('/', "#");
                    tops.push((o, Some(format!("{name}.prog.abap"))));
                }
            }
        }
        if tops.is_empty() {
            return;
        }
        let mut fields: Vec<(Span, String)> = Vec::new();
        let mut in_line = false;
        for stmt in file.statements() {
            match stmt.kind() {
                K::SelectionScreenStmt => {
                    let concat = concat_upper(&stmt);
                    if concat.contains("BEGIN OF LINE") {
                        in_line = true;
                    } else if concat.contains("END OF LINE") {
                        in_line = false;
                    }
                }
                K::ParametersStmt | K::SelectOptionsStmt if !in_line => {
                    if concat_upper(&stmt).contains("NO-DISPLAY") {
                        continue;
                    }
                    let name = stmt
                        .syntax()
                        .children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .find(|t| t.kind() == K::Ident);
                    if let Some(t) = name {
                        fields.push((token_span(&t), t.text().to_uppercase()));
                    }
                }
                _ => {}
            }
        }
        for (top, suffix) in &tops {
            let texts: HashSet<&str> = registry
                .files_of(*top)
                .filter(|(_, i)| i.metadata)
                .flat_map(|(_, i)| i.selection_texts.iter().map(String::as_str))
                .collect();
            for (span, name) in &fields {
                if !texts.contains(name.as_str()) {
                    let suffix = suffix.as_ref().map(|s| format!(", {s}")).unwrap_or_default();
                    cx.report(*span, format!("Selection text missing for \"{name}\"{suffix}"));
                }
            }
        }
    }
}

declare_rule!(SelectionScreenTextsMissing);
