//! `check_text_elements`: text symbols that exist and match the code.

use crate::util::{has_syntax_errors, token_span, write_targets};
use crate::{Context, Group, Interests, Meta, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use kirigami_semantic::{FileId, ObjectId, Registry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

static META: Meta = Meta {
    id: "check_text_elements",
    title: "Check text elements",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Checks that the text symbols `TEXT-xxx` and `'...'(xxx)` exist in the text \
                  pool of the program, class or function group, and that the text of \
                  `'...'(xxx)` matches the text symbol. Includes use the text pool of their \
                  main program if there is exactly one.",
    bad_example: "WRITE 'Hello'(001). \" text symbol 001 is \"Hi\"",
    good_example: "WRITE 'Hi'(001).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CheckTextElements {}

fn is_key(s: &str) -> bool {
    s.len() == 3 && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

enum Found {
    /// `TEXT-xxx`: the key.
    Element(Span, String),
    /// `'...'(xxx)`: the key and the literal.
    String(Span, String, String),
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn text_element(node: &SyntaxNode) -> Option<Found> {
    let tokens = significant(node);
    let [text, dash, key] = tokens.as_slice() else { return None };
    (text.text().eq_ignore_ascii_case("TEXT") && dash.kind() == K::Dash && is_key(key.text()))
        .then(|| Found::Element(token_span(key), key.text().to_uppercase()))
}

fn text_string(node: &SyntaxNode) -> Option<Found> {
    let tokens = significant(node);
    let [lit, l, key, r] = tokens.as_slice() else { return None };
    (matches!(lit.kind(), K::CharLiteral | K::StringLiteral)
        && l.kind() == K::LParen
        && r.kind() == K::RParen
        && is_key(key.text()))
    .then(|| Found::String(token_span(key), key.text().to_uppercase(), lit.text().to_string()))
}

fn collect(stmt: &Statement, out: &mut Vec<Found>) {
    if stmt.kind() == K::SelectionScreenStmt {
        for t in significant(stmt.syntax()) {
            let text = t.text();
            if text.len() == 8 && text[..5].eq_ignore_ascii_case("TEXT-") && is_key(&text[5..]) {
                let span = token_span(&t);
                out.push(Found::Element(Span::new(span.start + 5, span.end), text[5..].to_uppercase()));
            }
        }
        return;
    }
    // abaplint reads `TEXT-xxx` after `DEFAULT` and `VALUE` of declarations
    // as a field
    let declaration = matches!(
        stmt.kind(),
        K::ParametersStmt | K::SelectOptionsStmt | K::DataStmt | K::ConstantsStmt | K::StaticsStmt
    );
    let targets = write_targets(stmt);
    for node in stmt.syntax().descendants() {
        match node.kind() {
            K::PathExpr if !declaration && !targets.contains(&node) => out.extend(text_element(&node)),
            K::Literal => out.extend(text_string(&node)),
            _ => {}
        }
    }
}

/// The file name of a file as abapGit writes it.
fn file_name(registry: &Registry, file: FileId) -> Option<String> {
    let name = registry.name_of(file)?;
    let mut out = format!("{}.{}", name.object_name.to_lowercase().replace('/', "#"), name.object_type.to_lowercase());
    if let Some(part) = &name.part {
        out.push('.');
        out.push_str(part);
    }
    out.push_str(".abap");
    Some(out)
}

fn texts(registry: &Registry, object: ObjectId) -> HashMap<&str, &str> {
    registry
        .files_of(object)
        .filter(|(_, i)| i.metadata)
        .flat_map(|(_, i)| i.text_symbols.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .collect()
}

impl Rule for CheckTextElements {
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
        if has_syntax_errors(cx) {
            return;
        }
        let mut found = Vec::new();
        for stmt in file.statements() {
            collect(&stmt, &mut found);
        }
        if found.is_empty() {
            return;
        }
        let registry = cx.registry;
        let Some(own) = registry.object_of(cx.file.id) else { return };
        let mains = registry.include_graph().mains(cx.file.id);
        let (object, suffix) = match mains.as_slice() {
            [main] => {
                let object = registry.object_of(*main).unwrap_or(own);
                let suffix = if *main == cx.file.id { None } else { file_name(registry, *main) };
                (object, suffix)
            }
            _ => (own, None),
        };
        let texts = texts(registry, object);
        let suffix = suffix.map(|s| format!(", {s}")).unwrap_or_default();
        let mut out = Vec::new();
        for f in found {
            match f {
                Found::Element(span, key) => {
                    if !texts.contains_key(key.as_str()) {
                        out.push((span, format!("Text element \"{key}\" not found{suffix}")));
                    }
                }
                Found::String(span, key, code) => match texts.get(key.as_str()) {
                    None => out.push((span, format!("Text element \"{key}\" not found{suffix}"))),
                    Some(entry) => {
                        let quoted = if code.starts_with('\'') {
                            entry.replace('\'', "''")
                        } else {
                            entry.to_string()
                        };
                        if code != format!("'{quoted}'") && code != format!("`{quoted}`") {
                            out.push((span, "Text does not match text element".to_string()));
                        }
                    }
                },
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(CheckTextElements);
