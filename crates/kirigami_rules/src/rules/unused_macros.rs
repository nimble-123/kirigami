//! `unused_macros`: macro definitions that nothing calls.

use crate::util::{delete_statement, node_span, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::FileId;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

static META: Meta = Meta {
    id: "unused_macros",
    title: "Unused macros",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports macro definitions that no statement calls: neither in the file \
                  itself nor in a program that includes it, nor in the body of a macro that \
                  is called. The fix removes the definition.",
    bad_example: "DEFINE foobar1.\n  WRITE 'hello'.\nEND-OF-DEFINITION.",
    good_example: "DEFINE foobar2.\n  WRITE 'hello'.\nEND-OF-DEFINITION.\nfoobar2.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "skip_names",
        description: "Macros to skip, written in upper case.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedMacros {
    pub skip_names: Vec<String>,
}

impl Rule for UnusedMacros {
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
        if info.macros.is_empty() {
            return;
        }
        // the files whose statements may call the macros: this one and
        // those that include it
        let graph = registry.include_graph();
        let mut callers: Vec<FileId> = vec![cx.file.id];
        let mut seen = HashSet::from([cx.file.id]);
        let mut i = 0;
        while i < callers.len() {
            for &up in graph.includers(callers[i]) {
                if seen.insert(up) {
                    callers.push(up);
                }
            }
            i += 1;
        }
        let mut used: HashSet<&str> = HashSet::new();
        let mut work: Vec<&str> = Vec::new();
        for f in &callers {
            for call in &registry.info(*f).macro_calls {
                if used.insert(call) {
                    work.push(call);
                }
            }
        }
        while let Some(name) = work.pop() {
            for f in &callers {
                for m in registry.info(*f).macros.iter().filter(|m| m.name == name) {
                    for call in &m.calls {
                        if used.insert(call) {
                            work.push(call);
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        for block in file.syntax().descendants().filter(|n| n.kind() == K::DefineBlock) {
            let Some(token) = block
                .children()
                .find(|n| n.kind() == K::DefineStmt)
                .and_then(|d| {
                    d.children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .nth(1)
                })
            else {
                continue;
            };
            // abaplint's lexer splits `ins-lg` and names the macro by `ins`
            let text = token.text();
            let first = match text.find('-') {
                Some(i) if i > 0 => &text[..i],
                _ => text,
            };
            if used.contains(text.to_uppercase().as_str()) || self.skip_names.contains(&first.to_uppercase()) {
                continue;
            }
            let mut span = token_span(&token);
            span.end = span.start + first.len() as u32;
            out.push((span, first.to_string(), node_span(&block)));
        }
        for (span, name, whole) in out {
            let edit = delete_statement(cx.text(), whole);
            cx.report_with_fix(
                span,
                format!("Unused macro definition: {name}"),
                Fix::safe("Remove the macro", vec![edit]),
            );
        }
    }
}

declare_rule!(UnusedMacros);
