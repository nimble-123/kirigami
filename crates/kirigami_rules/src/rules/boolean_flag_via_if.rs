//! `boolean_flag_via_if`: a flag initialized to false and set to true in a
//! single `IF`, better `xsdbool( )`.

use crate::flow::{Kind, Procedure, if_branches, if_structure, object_supported, plain_data, plain_move};
use crate::rules::constant_condition::{character_constant, constant_value, same_characters};
use crate::util::{delete_statement, node_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_semantic::exprtype::FileTyper;
use kirigami_semantic::types::Type;
use rowan::NodeOrToken;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "boolean_flag_via_if",
    title: "Boolean flag via IF",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `DATA(f) = VALUE abap_bool( ).`, `DATA(f) = abap_false.` or `DATA f \
                  TYPE abap_bool.`, later followed by `IF cond. f = abap_true. ENDIF.`, when `f` \
                  is a local variable of type `c LENGTH 1` whose address is never taken, the `IF` \
                  has no `ELSEIF` or `ELSE`, holds only `f = abap_true.` and no comments, `f` has \
                  no other write and is not read before the `IF`, and the `IF` is in the same block \
                  and loop as the declaration (for `DATA f TYPE abap_bool.` neither may be in a \
                  loop). Objects with syntax errors and procedures with dynamic code, `INCLUDE`, \
                  test seams, enhancements or native SQL are skipped. The fix replaces the `IF` \
                  with `DATA(f) = xsdbool( cond ).` and deletes an inline declaration, or keeps \
                  `DATA f TYPE abap_bool.` and writes `f = xsdbool( cond ).`.",
    bad_example: "DATA(lv_found) = abap_false.\nIF line_exists( lt_rows[ id = lv_id ] ).\n  lv_found = abap_true.\nENDIF.",
    good_example: "DATA(lv_found) = xsdbool( line_exists( lt_rows[ id = lv_id ] ) ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BooleanFlagViaIf {}

fn char_value(ft: &FileTyper<'_, '_>, source: &SyntaxNode) -> Option<String> {
    character_constant(source).or_else(|| constant_value(ft, source))
}

type SyntaxNode = kirigami_parser::abap::SyntaxNode;

/// `DATA(f) = VALUE abap_bool( ).`, `DATA(f) = abap_false.` or `DATA f TYPE abap_bool.`
fn initially_false(ft: &FileTyper<'_, '_>, inline: bool, declaration: &SyntaxNode) -> bool {
    if !inline {
        return plain_data(declaration)
            && Statement::cast(declaration.clone()).is_some_and(|s| s.chain().is_none());
    }
    let Some((target, op, source)) = plain_move(declaration) else { return false };
    if op != "=" || target.kind() != K::InlineDecl {
        return false;
    }
    char_value(ft, &source).is_some_and(|c| same_characters(&c, ""))
        || crate::flow::initial_value_declaration(declaration)
}

/// The single field token of a target.
fn single_target(target: &SyntaxNode) -> Option<kirigami_parser::abap::SyntaxToken> {
    if target.kind() != K::PathExpr {
        return None;
    }
    let mut tokens = target
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|t| !t.kind().is_trivia());
    let first = tokens.next()?;
    (tokens.next().is_none() && first.kind() == K::Ident).then_some(first)
}

impl Rule for BooleanFlagViaIf {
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
        if info.symbols.decls.is_empty() || !object_supported(cx) {
            return;
        }
        let text = cx.text();
        let found = with_file_typer(cx, file, |ft| {
            let mut found: Vec<(Span, String, Fix)> = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                for v in &p.locals {
                    let declaration = &p.statements[v.declaration].node;
                    if ft.decl_type(v.decl) != Type::Char(1) || v.escapes() {
                        continue;
                    }
                    let mut writes = v.writes();
                    let (Some(write), None) = (writes.next(), writes.next()) else { continue };
                    if !initially_false(ft, v.inline, declaration) || write.statement == 0 {
                        continue;
                    }
                    let Some((target, op, source)) = plain_move(&p.statements[write.statement].node) else {
                        continue;
                    };
                    if op != "="
                        || !char_value(ft, &source).is_some_and(|c| same_characters(&c, "X"))
                        || single_target(&target).as_ref() != Some(&write.token)
                    {
                        continue;
                    }
                    let check_index = write.statement - 1;
                    let check = &p.statements[check_index].node;
                    if check.kind() != K::IfStmt
                        || Statement::cast(check.clone()).is_some_and(|s| s.chain().is_some())
                    {
                        continue;
                    }
                    let Some(structure) = if_structure(check) else { continue };
                    let Some(end_if) = structure.children().find(|n| n.kind() == K::EndIfStmt) else {
                        continue;
                    };
                    let Some(branches) = if_branches(&structure) else { continue };
                    if branches.len() != 1
                        || branches[0]
                            .body
                            .as_ref()
                            .map_or(0, |b| b.descendants().filter(|n| n.kind().is_statement()).count())
                            != 1
                    {
                        continue;
                    }
                    let Some(end_index) = p.index_of(&end_if) else { continue };
                    let si = &p.statements[check_index];
                    let sd = &p.statements[v.declaration];
                    if si.block != sd.block
                        || !p.same_loop(check_index, v.declaration)
                        || (!v.inline && (si.loop_.is_some() || sd.loop_.is_some()))
                        || v.occurrences.iter().any(|o| o.kind == Kind::Read && o.statement <= end_index)
                        || structure
                            .descendants_with_tokens()
                            .any(|e| matches!(e.kind(), K::StarComment | K::QuoteComment | K::DocComment | K::PseudoComment))
                    {
                        continue;
                    }
                    let Some(cond) = check.children().find(|n| !n.kind().is_trivia()) else {
                        continue;
                    };
                    let name = write.token.text();
                    let start = node_span(check).start;
                    let end = node_span(&end_if).end;
                    let assignment = format!(
                        "{} = xsdbool( {} ).",
                        if v.inline { format!("DATA({name})") } else { name.to_string() },
                        cond.text().to_string().trim()
                    );
                    let mut edits = vec![TextEdit::replace(Span { start, end }, assignment)];
                    if v.inline {
                        edits.push(delete_statement(text, node_span(declaration)));
                    }
                    found.push((
                        node_span(check),
                        format!("Use xsdbool to set {name}"),
                        Fix {
                            title: format!("Set {name} with xsdbool"),
                            edits,
                            safe: false,
                        },
                    ));
                }
            }
            found
        });
        for (span, message, fix) in found {
            cx.report_with_fix(span, message, fix);
        }
    }
}

declare_rule!(BooleanFlagViaIf);
