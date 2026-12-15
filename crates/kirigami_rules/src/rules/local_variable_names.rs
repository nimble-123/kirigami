//! `local_variable_names`: patterns for local variables, constants and
//! field symbols in methods, forms and function modules.

use crate::naming::{self, DeclShape, Pattern, PatternKind, Patterns};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "local_variable_names",
    title: "Local variable naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for local variables, constants \
                  and field symbols. Regexes are case-insensitive.",
    bad_example: "FORM bar.\n  DATA foo.\nENDFORM.",
    good_example: "FORM bar.\n  DATA lv_foo.\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "expected_data", description: "The pattern for local variables (default `^L._.+$`)." },
        OptionDoc { name: "expected_constant", description: "The pattern for local constants (default `^LC_.+$`)." },
        OptionDoc { name: "expected_fs", description: "The pattern for field symbols (default `^<L._.+>$`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalVariableNames {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    #[serde(alias = "expectedData")]
    pub expected_data: String,
    #[serde(alias = "expectedConstant")]
    pub expected_constant: String,
    #[serde(alias = "expectedFS")]
    pub expected_fs: String,
    #[serde(skip)]
    compiled: [Pattern; 3],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for LocalVariableNames {
    fn default() -> LocalVariableNames {
        LocalVariableNames {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            expected_data: "^L._.+$".into(),
            expected_constant: "^LC_.+$".into(),
            expected_fs: "^<L._.+>$".into(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

const DATA: usize = 0;
const CONSTANT: usize = 1;
const FS: usize = 2;

/// The first name token directly in `node`.
fn name_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Ident)
}

impl LocalVariableNames {
    fn check(&self, block: &SyntaxNode, cx: &mut Context<'_>) {
        let ignored = self.ignored.get(&self.ignore_patterns);
        let mut data_nesting = 0i32;
        let mut constant_nesting = 0i32;
        for node in block.descendants() {
            let (which, token) = match node.kind() {
                K::DataStmt => {
                    let Some((shape, t)) = naming::declaration(&node) else { continue };
                    let check = match shape {
                        DeclShape::Plain => data_nesting == 0,
                        DeclShape::Begin => {
                            data_nesting += 1;
                            data_nesting == 1
                        }
                        DeclShape::End => {
                            data_nesting -= 1;
                            false
                        }
                        DeclShape::Other => false,
                    };
                    if !check {
                        continue;
                    }
                    (DATA, t)
                }
                K::ConstantsStmt => {
                    let Some((shape, t)) = naming::declaration(&node) else { continue };
                    match shape {
                        DeclShape::Plain if constant_nesting == 0 => (CONSTANT, t),
                        DeclShape::Begin => {
                            constant_nesting += 1;
                            continue;
                        }
                        DeclShape::End => {
                            constant_nesting -= 1;
                            continue;
                        }
                        _ => continue,
                    }
                }
                K::FieldSymbolStmt => {
                    let Some(t) = name_token(&node) else { continue };
                    (FS, t)
                }
                K::InlineDecl => {
                    let Some(keyword) = node.first_token() else { continue };
                    let which = match keyword.text().to_ascii_uppercase().as_str() {
                        "DATA" | "FINAL" => DATA,
                        "FIELD-SYMBOL" => FS,
                        _ => continue,
                    };
                    let Some(t) = name_token(&node) else { continue };
                    (which, t)
                }
                _ => continue,
            };
            // abaplint checks the first token of the name: `foo` of `foo-bar`
            let text = token.text();
            let name = &text[..text.find('-').filter(|_| which != FS).unwrap_or(text.len())];
            let source = match which {
                DATA => &self.expected_data,
                CONSTANT => &self.expected_constant,
                _ => &self.expected_fs,
            };
            if naming::violates(name, self.compiled[which].get(source), self.pattern_kind, &self.ignore_names, ignored) {
                let start = u32::from(token.text_range().start());
                let span = Span::new(start, start + name.len() as u32);
                cx.report(span, naming::message("Local variable name", self.pattern_kind, source, name));
            }
        }
    }
}

impl Rule for LocalVariableNames {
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
        for block in file
            .syntax()
            .descendants()
            .filter(|n| matches!(n.kind(), K::FormBlock | K::MethodBlock | K::FunctionBlock))
        {
            self.check(&block, cx);
        }
    }
}

declare_rule!(LocalVariableNames);
