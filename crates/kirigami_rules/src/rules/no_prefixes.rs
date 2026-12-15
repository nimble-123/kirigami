//! `no_prefixes`: no Hungarian notation in names.

use crate::util::{concat_node, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, Declaration, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_prefixes",
    title: "No prefixes",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports names with Hungarian notation: variables, statics, field symbols, \
                  constants, types and method parameters whose name matches the pattern of its \
                  kind (case-insensitive regular expressions, empty turns a kind off). After \
                  each kind, the check stops once `max_issues_per_file` findings are reached.",
    bad_example: "DATA lv_foo TYPE i.",
    good_example: "DATA foo TYPE i.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "data", description: "DATA, CLASS-DATA, DATA( ), FINAL( ) (default `^[LGM].?_`)." },
        OptionDoc { name: "statics", description: "STATICS (default `^S.?_`)." },
        OptionDoc { name: "field_symbols", description: "FIELD-SYMBOLS and FIELD-SYMBOL( ) (default `^<[LGM].?_`)." },
        OptionDoc { name: "constants", description: "CONSTANTS (default `^[LGM]?C.?_`)." },
        OptionDoc { name: "types", description: "TYPES, also enumerations and meshes (default `^TY_`)." },
        OptionDoc { name: "method_parameters", description: "Parameters of METHODS (default `^[ICER].?_`)." },
        OptionDoc { name: "allow_is_prefix_boolean", description: "Skip parameters typed `abap_bool` (default on)." },
        OptionDoc { name: "max_issues_per_file", description: "The limit above; 10 if not set or below 1." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoPrefixes {
    pub data: String,
    pub statics: String,
    pub field_symbols: String,
    pub constants: String,
    pub types: String,
    pub method_parameters: String,
    pub allow_is_prefix_boolean: bool,
    pub max_issues_per_file: Option<i64>,
}

impl Default for NoPrefixes {
    fn default() -> NoPrefixes {
        NoPrefixes {
            data: "^[LGM].?_".into(),
            statics: "^S.?_".into(),
            field_symbols: "^<[LGM].?_".into(),
            constants: "^[LGM]?C.?_".into(),
            types: "^TY_".into(),
            method_parameters: "^[ICER].?_".into(),
            allow_is_prefix_boolean: true,
            max_issues_per_file: Some(10),
        }
    }
}

fn compile(pattern: &str) -> Option<Regex> {
    if pattern.is_empty() {
        return None;
    }
    RegexBuilder::new(pattern).case_insensitive(true).build().ok()
}

/// The name a declaration statement declares, unless it ends a structure.
fn declared_name(stmt: &SyntaxNode) -> Option<SyntaxToken> {
    let decl = stmt.children().find_map(Declaration::cast)?;
    if decl.is_end() {
        return None;
    }
    decl.syntax()
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == K::Ident)
}

/// The parameters of a METHODS statement: name token and type name.
fn method_parameters(stmt: &SyntaxNode) -> Vec<(SyntaxToken, String)> {
    let type_of = |n: &SyntaxNode| {
        n.descendants()
            .find(|d| d.kind() == K::TypeName)
            .map(|t| concat_node(&t).to_ascii_uppercase())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    let mut returning = false;
    let mut event = false;
    for e in stmt.children_with_tokens() {
        match e {
            rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                let w = t.text().to_ascii_uppercase();
                if w == "EVENT" {
                    event = true;
                }
                returning = w == "RETURNING" || (returning && w == "VALUE");
            }
            rowan::NodeOrToken::Token(t) if t.kind() == K::Ident && returning => {
                // RETURNING VALUE(name) TYPE …: the type follows as a sibling
                let ty = t
                    .parent()
                    .and_then(|p| p.children().find(|c| c.kind() == K::TypeSpec && c.text_range().start() > t.text_range().start()))
                    .map(|s| type_of(&s))
                    .unwrap_or_default();
                out.push((t, ty));
                returning = false;
            }
            rowan::NodeOrToken::Node(n) if n.kind() == K::Parameter && !event => {
                let name = n
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident);
                if let Some(name) = name {
                    out.push((name, type_of(&n)));
                }
            }
            _ => {}
        }
    }
    out
}

impl Rule for NoPrefixes {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        let max = self.max_issues_per_file.filter(|m| *m >= 1).unwrap_or(10) as usize;
        let statements: Vec<_> = file.statements().collect();
        let mut found: Vec<SyntaxToken> = Vec::new();
        let check = |regex: &Option<Regex>, token: Option<SyntaxToken>, found: &mut Vec<SyntaxToken>| {
            if let (Some(r), Some(t)) = (regex, token)
                && r.is_match(t.text())
            {
                found.push(t);
            }
        };
        let inline = |keywords: &[&str]| {
            file.syntax()
                .descendants()
                .filter(|n| n.kind() == K::InlineDecl)
                .filter(|n| {
                    n.first_token()
                        .is_some_and(|t| keywords.iter().any(|k| t.text().eq_ignore_ascii_case(k)))
                })
                .filter_map(|n| {
                    n.children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .find(|t| t.kind() == K::Ident)
                })
                .collect::<Vec<_>>()
        };

        let data = compile(&self.data);
        for s in statements.iter().filter(|s| matches!(s.kind(), K::DataStmt | K::ClassDataStmt)) {
            check(&data, declared_name(s.syntax()), &mut found);
        }
        for t in inline(&["DATA", "FINAL"]) {
            check(&data, Some(t), &mut found);
        }
        if found.len() < max {
            let statics = compile(&self.statics);
            for s in statements.iter().filter(|s| s.kind() == K::StaticsStmt) {
                check(&statics, declared_name(s.syntax()), &mut found);
            }
        }
        if found.len() < max {
            let fs = compile(&self.field_symbols);
            for s in statements.iter().filter(|s| s.kind() == K::FieldSymbolStmt) {
                let name = s
                    .syntax()
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| t.kind() == K::Ident);
                check(&fs, name, &mut found);
            }
            for t in inline(&["FIELD-SYMBOL"]) {
                check(&fs, Some(t), &mut found);
            }
        }
        if found.len() < max {
            let constants = compile(&self.constants);
            for s in statements.iter().filter(|s| s.kind() == K::ConstantsStmt) {
                check(&constants, declared_name(s.syntax()), &mut found);
            }
        }
        if found.len() < max {
            let types = compile(&self.types);
            for s in statements.iter().filter(|s| s.kind() == K::TypesStmt) {
                check(&types, declared_name(s.syntax()), &mut found);
            }
        }
        if found.len() < max
            && let Some(regex) = compile(&self.method_parameters)
        {
            for s in statements.iter().filter(|s| matches!(s.kind(), K::MethodsStmt | K::ClassMethodsStmt)) {
                for (name, ty) in method_parameters(s.syntax()) {
                    if self.allow_is_prefix_boolean && ty == "ABAP_BOOL" {
                        continue;
                    }
                    if regex.is_match(name.text()) {
                        found.push(name);
                    }
                }
            }
        }
        for t in found {
            cx.report(token_span(&t), "Avoid hungarian notation");
        }
    }
}

declare_rule!(NoPrefixes);
