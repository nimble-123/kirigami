//! `try_cast_empty_catch`: a down cast in `TRY` with an empty
//! `CATCH cx_sy_move_cast_error`.

use crate::flow::{Procedure, object_supported, plain_move, plain_target};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "try_cast_empty_catch",
    title: "TRY around cast with empty CATCH",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `TRY. a ?= b. CATCH cx_sy_move_cast_error. ENDTRY.` when the cast is the \
                  only statement of the `TRY`, the only `CATCH` is for `cx_sy_move_cast_error` \
                  without `INTO` and is empty, there is no `CLEANUP` and no comment, `a` has a \
                  class or interface type other than `REF TO object`, and `b` is a plain data \
                  object without calls. The fix writes \
                  `IF b IS INSTANCE OF <type> OR b IS INITIAL. a ?= b. ENDIF.` Objects with syntax \
                  errors or macros and procedures with dynamic parts are not checked.",
    bad_example: "TRY.\n    lo_node ?= io_object.\n  CATCH cx_sy_move_cast_error.\nENDTRY.",
    good_example: "IF io_object IS INSTANCE OF zcl_node OR io_object IS INITIAL.\n  lo_node ?= io_object.\nENDIF.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TryCastEmptyCatch {}

fn statements(node: &SyntaxNode) -> Vec<SyntaxNode> {
    node.descendants().filter(|n| n.kind().is_statement()).collect()
}

fn unchained(node: &SyntaxNode) -> bool {
    Statement::cast(node.clone()).is_some_and(|s| s.chain().is_none())
}

impl Rule for TryCastEmptyCatch {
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
        let info = cx.registry.info(cx.file.id);
        if !file.syntax().descendants().any(|n| n.kind() == K::TryBlock) || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, Fix)> = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                for block in p.block.descendants().filter(|n| n.kind() == K::TryBlock) {
                    let children: Vec<SyntaxNode> = block.children().collect();
                    let [try_stmt, body, catch, end_try] = children.as_slice() else { continue };
                    if try_stmt.kind() != K::TryStmt
                        || !unchained(try_stmt)
                        || body.kind() != K::Body
                        || catch.kind() != K::CatchClause
                        || end_try.kind() != K::EndTryStmt
                        || !unchained(end_try)
                    {
                        continue;
                    }
                    let body_statements = statements(body);
                    let catch_statements = statements(catch);
                    let [cast] = body_statements.as_slice() else { continue };
                    let [catch_stmt] = catch_statements.as_slice() else { continue };
                    let Some(catch_tokens) = Statement::cast(catch_stmt.clone())
                        .filter(|s| s.chain().is_none())
                        .map(|s| s.tokens().iter().map(|t| t.text().to_ascii_uppercase()).collect::<Vec<_>>())
                    else {
                        continue;
                    };
                    if catch_tokens != ["CATCH", "CX_SY_MOVE_CAST_ERROR"] {
                        continue;
                    }
                    let Some((target, operator, source)) = plain_move(cast) else { continue };
                    if operator != "?=" || !plain_target(&source) || !plain_target(&target) {
                        continue;
                    }
                    let first = source
                        .children_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .next()
                        .map(|t| t.text().to_ascii_uppercase());
                    if matches!(first.as_deref(), Some("SY" | "SYST" | "ME")) {
                        continue;
                    }
                    let source_type = ft.type_of(&source);
                    if source_type.is_unknown() || source_type.is_void() || source_type.is_generic() {
                        continue;
                    }
                    let Type::ObjectRef(class) = ft.type_of(&target) else { continue };
                    if class.eq_ignore_ascii_case("OBJECT") {
                        continue;
                    }
                    if block
                        .descendants_with_tokens()
                        .filter_map(NodeOrToken::into_token)
                        .any(|t| t.kind().is_comment())
                    {
                        continue;
                    }
                    let Some(end_token) = end_try.first_token() else { continue };
                    let src = source.text().to_string();
                    let src = src.trim();
                    let condition = format!(
                        "IF {src} IS INSTANCE OF {} OR {src} IS INITIAL.",
                        class.to_ascii_lowercase()
                    );
                    let edits = vec![
                        TextEdit::replace(node_span(try_stmt), condition),
                        delete_statement(text, node_span(catch_stmt)),
                        TextEdit::replace(token_span(&end_token), "ENDIF".to_string()),
                    ];
                    found.push((
                        node_span(try_stmt),
                        Fix {
                            title: "Use IS INSTANCE OF".to_string(),
                            edits,
                            safe: false,
                        },
                    ));
                }
            }
            found
        });
        for (span, fix) in found {
            cx.report_with_fix(
                span,
                "Check with IS INSTANCE OF instead of catching cx_sy_move_cast_error".to_string(),
                fix,
            );
        }
    }
}

declare_rule!(TryCastEmptyCatch);
