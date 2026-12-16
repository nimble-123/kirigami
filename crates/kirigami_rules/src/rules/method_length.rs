//! `method_length`: methods, forms and function modules with too many
//! statements, or none.

use crate::util::{direct_keyword, node_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, Block, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "method_length",
    title: "Method/Form/Function Module Length",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Counts the statements of methods, forms and function modules, the parts of \
                  chained statements one by one, and reports those longer than `statements` \
                  and, with `error_when_empty`, empty ones. Empty methods of abstract classes are \
                  fine. https://github.com/SAP/styleguides/blob/main/clean-abap/CleanABAP.md#keep-methods-small",
    bad_example: "METHOD run.\nENDMETHOD.",
    good_example: "METHOD run.\n  do_it( ).\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "statements",
            description: "Maximum number of statements.",
        },
        OptionDoc {
            name: "error_when_empty",
            description: "Report empty methods, forms and function modules.",
        },
        OptionDoc {
            name: "ignore_test_classes",
            description: "Skip global test classes and `.testclasses.` files.",
        },
        OptionDoc {
            name: "check_forms",
            description: "Check forms.",
        },
        OptionDoc {
            name: "check_function_modules",
            description: "Check function modules.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MethodLength {
    pub statements: usize,
    pub error_when_empty: bool,
    pub ignore_test_classes: bool,
    pub check_forms: bool,
    pub check_function_modules: bool,
}

impl Default for MethodLength {
    fn default() -> MethodLength {
        MethodLength {
            statements: 100,
            error_when_empty: true,
            ignore_test_classes: false,
            check_forms: true,
            check_function_modules: true,
        }
    }
}

/// The class definition statement of `name` in the file.
fn class_definition(file: &SourceFile, name: &str) -> Option<Statement> {
    file.statements().find(|s| {
        s.kind() == K::ClassDefinitionStmt
            && s.name().is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

fn has_words(stmt: &Statement, words: &[&str]) -> bool {
    let tokens = stmt.tokens();
    tokens.windows(words.len()).any(|w| {
        w.iter()
            .zip(words)
            .all(|(t, word)| t.text().eq_ignore_ascii_case(word))
    })
}

impl Rule for MethodLength {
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
        if self.ignore_test_classes {
            if cx.file.path.contains(".testclasses.") {
                return;
            }
            let global_test_class = cx.file.name.is_some_and(|n| n.object_type == "CLAS")
                && class_definition(file, cx.file.name.map_or("", |n| n.object_name.as_str()))
                    .is_some_and(|d| has_words(&d, &["FOR", "TESTING"]));
            if global_test_class {
                return;
            }
        }
        for block in file.blocks() {
            let what = match block.kind() {
                K::MethodBlock => "METHOD",
                K::FormBlock if self.check_forms => "FORM",
                K::FunctionBlock if self.check_function_modules => "FUNCTION MODULE",
                _ => continue,
            };
            let Some(opener) = block.opener() else { continue };
            if block.closer().is_none() {
                continue;
            }
            let count = block
                .body()
                .map(|b| {
                    kirigami_parser::abap::ast::structure(&b)
                        .filter(|n| n.kind().is_statement() && n.kind() != K::EmptyStmt)
                        .count()
                        + macro_bodies(&b)
                })
                .unwrap_or(0);
            let span = node_span(opener.syntax());
            // the SQLScript body of an AMDP method is no ABAP, but not empty
            let native = || {
                block.syntax().descendants_with_tokens().any(|e| {
                    e.as_token()
                        .is_some_and(|t| t.kind() == K::Opaque && !t.text().trim().is_empty())
                })
            };
            if count == 0 {
                if self.error_when_empty && !self.in_abstract_class(file, &block) && !native() {
                    cx.report(span, format!("Empty {what}"));
                }
            } else if count > self.statements {
                cx.report(
                    span,
                    format!(
                        "Reduce {what} length to max {} statements, currently {count}",
                        self.statements
                    ),
                );
            }
        }
    }
}

/// The statements in the bodies of the macros defined in a block, which
/// abaplint counts as statements of the block.
fn macro_bodies(body: &kirigami_parser::abap::SyntaxNode) -> usize {
    body.descendants()
        .filter(|n| n.kind() == K::DefineBlock)
        .flat_map(|n| n.children_with_tokens().filter_map(|e| e.into_token()))
        .filter(|t| t.kind() == K::Opaque)
        .map(|t| kirigami_parser::abap::macros::body_statements(t.text()).len())
        .sum()
}

impl MethodLength {
    /// Whether the method's class is defined `ABSTRACT` in the same file.
    fn in_abstract_class(&self, file: &SourceFile, method: &Block) -> bool {
        if method.kind() != K::MethodBlock {
            return false;
        }
        let Some(class) = method
            .parent_block()
            .filter(|b| b.kind() == K::ClassImplementationBlock)
            .and_then(|b| b.name())
        else {
            return false;
        };
        class_definition(file, &class)
            .is_some_and(|d| direct_keyword(d.syntax(), "ABSTRACT").is_some())
    }
}

declare_rule!(MethodLength);
