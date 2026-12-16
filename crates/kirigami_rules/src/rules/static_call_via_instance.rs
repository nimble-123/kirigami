//! `static_call_via_instance`: a static method called through an instance
//! (`lo_x->static_method( )`).

use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "static_call_via_instance",
    title: "Static call via instance variable",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide],
    severity: Severity::Error,
    description: "Reports calls of static methods (`CLASS-METHODS`) through an instance with \
                  `->`; call them through the class with `=>`. Only calls whose instance has a \
                  known class are checked. \
                  <https://github.com/SAP/styleguides/blob/main/clean-abap/CleanABAP.md#dont-call-static-methods-through-instance-variables>",
    bad_example: "METHOD run.\n  NEW lcl_helper( )->static_method( ).\nENDMETHOD.",
    good_example: "METHOD run.\n  lcl_helper=>static_method( ).\nENDMETHOD.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_in_testclass_includes",
        description: "Allow such calls in test class includes (default false).",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StaticCallViaInstance {
    pub allow_in_testclass_includes: bool,
}

impl Rule for StaticCallViaInstance {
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
        if self.allow_in_testclass_includes && cx.file.path.contains(".testclasses.") {
            return;
        }
        // calls: the path, the index of `->` and the method name
        let mut calls = Vec::new();
        for path in file.syntax().descendants().filter(|n| n.kind() == K::PathExpr) {
            let elements: Vec<_> = path
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia())
                .collect();
            let call_method = path.parent().is_some_and(|p| p.kind() == K::CallMethodStmt);
            for i in 0..elements.len() {
                let NodeOrToken::Token(sel) = &elements[i] else { continue };
                if sel.kind() != K::Selector || sel.text() != "->" {
                    continue;
                }
                let Some(NodeOrToken::Token(name)) = elements.get(i + 1) else { continue };
                if name.kind() != K::Ident {
                    continue;
                }
                let mut method = name.text().to_ascii_uppercase();
                let mut end = i + 2;
                // `ref->intf~meth( )`
                if let (Some(NodeOrToken::Token(tilde)), Some(NodeOrToken::Token(m))) =
                    (elements.get(i + 2), elements.get(i + 3))
                    && tilde.text() == "~"
                    && m.kind() == K::Ident
                {
                    method = format!("{method}~{}", m.text().to_ascii_uppercase());
                    end = i + 4;
                }
                let args = matches!(elements.get(end), Some(NodeOrToken::Node(n)) if n.kind() == K::ArgList);
                if !args && !(call_method && end == elements.len()) {
                    continue;
                }
                calls.push((path.clone(), i, sel.clone(), method));
            }
        }
        if calls.is_empty() {
            return;
        }
        let found = with_file_typer(cx, file, |ft| {
            calls
                .into_iter()
                .filter(|(path, i, _, method)| match ft.path_prefix_type(path, *i) {
                    Type::ObjectRef(c) => ft
                        .typer
                        .method_def(&c, method)
                        .is_some_and(|(_, m)| m.is_static),
                    _ => false,
                })
                .map(|(_, _, sel, _)| token_span(&sel))
                .collect::<Vec<_>>()
        });
        for span in found {
            cx.report(span, "Avoid calling static method via instance");
        }
    }
}

declare_rule!(StaticCallViaInstance);
