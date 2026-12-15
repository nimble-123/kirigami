//! `no_comments_between_methods`: comments between the methods of a global
//! class, which the class editor cannot keep.

use crate::util::green_tokens;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_comments_between_methods",
    title: "No comments between methods in global classes",
    group: Group::Syntax,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Comments between the methods of a global class implementation cannot be \
                  kept by the class editor.",
    bad_example: "CLASS zcl_foo IMPLEMENTATION.\n  METHOD first.\n  ENDMETHOD.\n  \" comment\n  METHOD second.\n  ENDMETHOD.\nENDCLASS.",
    good_example: "CLASS zcl_foo IMPLEMENTATION.\n  METHOD first.\n  ENDMETHOD.\n  METHOD second.\n  ENDMETHOD.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoCommentsBetweenMethods {}

impl Rule for NoCommentsBetweenMethods {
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
        if !cx.file.name.is_some_and(|n| n.object_type == "CLAS" && n.is_main()) {
            return;
        }
        let (mut in_class, mut in_method) = (false, false);
        let mut out = Vec::new();
        green_tokens(file.syntax(), |t| {
            if t.kind.is_comment() {
                if in_class && !in_method {
                    out.push(Span::new(t.start, t.start + t.text.len() as u32));
                }
                return;
            }
            match t.parent {
                K::ClassImplementationStmt => in_class = true,
                K::EndClassStmt => in_class = false,
                K::MethodStmt => in_method = true,
                K::EndMethodStmt => in_method = false,
                _ => {}
            }
        });
        for span in out {
            cx.report(span, "Comment between methods in global class implementation");
        }
    }
}

declare_rule!(NoCommentsBetweenMethods);
