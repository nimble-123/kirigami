//! `copy_chain`: a value copied through a local variable that is used only
//! once, `v = src. x = v.`

use crate::flow::{
    Procedure, identical_types, initial_declaration, is_reference, object_supported, plain_clear, plain_move,
    single_field,
};
use crate::util::{delete_statement, node_span, token_span, with_file_typer};
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "copy_chain",
    title: "Copy chain",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports `v = src. x = v.` when `v` is a local variable declared with `DATA` \
                  without `VALUE`, written only there (and by `CLEAR v.` before), read only in \
                  `x = v.`, never escaping, `src` is another local variable that does not change \
                  in between, the assignment runs before the read on every path in the same \
                  loop, and `v` and `src` have identical types (or are both references, unless \
                  `x` is declared inline). Objects with syntax errors or macros and procedures \
                  with dynamic parts are not checked. The fix removes `v` and writes `x = src.`",
    bad_example: "DATA lv_copy TYPE string.\nlv_copy = lv_name.\nrv_result = lv_copy.",
    good_example: "rv_result = lv_name.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CopyChain {}

/// The target is one field, not declared inline: its token.
fn single_target(target: &SyntaxNode) -> Option<SyntaxToken> {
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

/// `CREATE OBJECT a [TYPE c] [EXPORTING ...].` without chain or pragmas:
/// the target and the class.
fn plain_create_object(node: &SyntaxNode) -> Option<(SyntaxNode, Option<SyntaxNode>)> {
    let stmt = Statement::cast(node.clone())?;
    if node.kind() != K::CreateObjectStmt || stmt.chain().is_some() || !stmt.pragmas().is_empty() {
        return None;
    }
    let mut target = None;
    let mut class = None;
    let mut after_type = false;
    for e in node.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
        match e {
            NodeOrToken::Token(t) if matches!(t.kind(), K::Keyword) => {
                let word = t.text().to_ascii_uppercase();
                match word.as_str() {
                    "CREATE" | "OBJECT" if target.is_none() => {}
                    "TYPE" if target.is_some() && class.is_none() => after_type = true,
                    _ => return None,
                }
            }
            NodeOrToken::Token(t) if t.kind() == K::Period => {}
            NodeOrToken::Node(n) if target.is_none() && n.kind() == K::PathExpr => target = Some(n),
            NodeOrToken::Node(n) if after_type && n.kind() == K::TypeName => {
                after_type = false;
                class = Some(n);
            }
            NodeOrToken::Node(n)
                if n.kind() == K::ParamGroup
                    && n.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("EXPORTING")) => {}
            _ => return None,
        }
    }
    if after_type {
        return None;
    }
    Some((target?, class))
}

/// `DATA a TYPE REF TO c. CREATE OBJECT a. b = a.`
fn create_object(
    p: &Procedure<'_>,
    v: &crate::flow::Variable<'_>,
    write: &crate::flow::Occurrence,
    read: &crate::flow::Occurrence,
    ft: &kirigami_semantic::exprtype::FileTyper<'_, '_>,
    info: &kirigami_semantic::info::FileInfo,
    text: &str,
) -> Option<(Span, String, Fix)> {
    use kirigami_semantic::types::Type;
    let (wi, ri) = (write.statement, read.statement);
    let (create_target, class) = plain_create_object(&p.statements[wi].node)?;
    let (use_target, op, use_source) = plain_move(&p.statements[ri].node)?;
    let target_token = single_target(&use_target)?;
    if op != "="
        || single_target(&create_target).is_none_or(|t| t != write.token)
        || single_field(&use_source).is_none_or(|t| t != read.token)
        || p.next_executed(wi) != Some(ri)
        || !p.statements[ri].simple
    {
        return None;
    }
    // the target is memory only this procedure reaches: a local variable or
    // the RETURNING parameter
    let name = target_token.text().to_ascii_uppercase();
    let local = p.locals.iter().find(|o| o.occurrences.iter().any(|x| x.token == target_token));
    let target_decl = match local {
        Some(l) => {
            if l.escapes() || l.declaration > wi || l.occurrences.iter().any(|o| o.statement == wi) {
                return None;
            }
            l.decl
        }
        None => {
            let method = p
                .block
                .children()
                .find(|n| n.kind() == K::MethodStmt)?
                .children()
                .find(|n| n.kind() == K::Name)?
                .text()
                .to_string()
                .trim()
                .to_ascii_uppercase();
            let decl = info.symbols.decls.iter().find(|d| {
                d.returning
                    && d.name == name
                    && matches!(&d.owner, kirigami_semantic::symbols::Owner::Member { method: Some(m), .. } if *m == method)
            })?;
            let occurrences = p.name_occurrences(&name);
            if occurrences
                .iter()
                .any(|o| o.kind == crate::flow::Kind::Escape || o.statement == wi)
                || p.locals.iter().any(|l| l.decl.name == name)
            {
                return None;
            }
            decl
        }
    };
    let ty = ft.decl_type(v.decl);
    let target_type = ft.decl_type(target_decl);
    if !matches!(ty, Type::ObjectRef(_)) || !matches!(target_type, Type::ObjectRef(_) | Type::GenericObjectRef) {
        return None;
    }
    let declaration = &p.statements[v.declaration].node;
    let mut replacement = use_target.text().to_string().trim().to_string();
    if class.is_none() && !identical_types(&ty, &target_type) {
        // the class of a, as written in its declaration
        let decl = declaration.children().find(|n| n.kind() == K::Declaration)?;
        let spec = decl.children().find(|n| n.kind() == K::TypeSpec)?;
        let type_name = spec.children().find(|n| n.kind() == K::TypeName)?;
        let words = spec
            .descendants_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .filter(|t| !t.kind().is_trivia())
            .count();
        if words != 3 {
            return None;
        }
        replacement = format!("{replacement} TYPE {}", type_name.text().to_string().trim());
    }
    let edits = vec![
        delete_statement(text, node_span(declaration)),
        TextEdit::replace(token_span(&write.token), replacement),
        delete_statement(text, node_span(&p.statements[ri].node)),
    ];
    let var_name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
    Some((
        node_span(&p.statements[ri].node),
        format!(
            "Copy chain via {var_name}, create the object in {} directly",
            use_target.text().to_string().trim()
        ),
        Fix {
            title: "Create the object directly".to_string(),
            edits,
            safe: false,
        },
    ))
}

fn chained(node: &SyntaxNode) -> bool {
    Statement::cast(node.clone()).is_some_and(|s| s.chain().is_some())
}

impl Rule for CopyChain {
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
                    if initial_declaration(&p, v).is_none() || chained(declaration) || v.escapes() {
                        continue;
                    }
                    let (clears, writes): (Vec<_>, Vec<_>) = v.writes().partition(|w| {
                        let n = &p.statements[w.statement].node;
                        plain_clear(n).is_some_and(|t| t == w.token) && !chained(n)
                    });
                    let reads: Vec<_> = v.reads().collect();
                    let ([write], [read]) = (writes.as_slice(), reads.as_slice()) else { continue };
                    let (wi, ri) = (write.statement, read.statement);
                    if p.statements[wi].node.kind() == K::CreateObjectStmt {
                        if clears.is_empty()
                            && let Some(f) = create_object(&p, v, write, read, ft, info, text)
                        {
                            found.push(f);
                        }
                        continue;
                    }
                    let (Some((_, op1, src)), Some((use_target, op2, use_source))) =
                        (plain_move(&p.statements[wi].node), plain_move(&p.statements[ri].node))
                    else {
                        continue;
                    };
                    let target_of_write = plain_move(&p.statements[wi].node).map(|m| m.0);
                    if op1 != "="
                        || op2 != "="
                        || target_of_write.as_ref().and_then(single_target).is_none_or(|t| t != write.token)
                        || single_field(&use_source).is_none_or(|t| t != read.token)
                        || clears.iter().any(|c| c.statement > wi)
                        || !p.dominates(wi, ri)
                        || !p.same_loop(wi, ri)
                    {
                        continue;
                    }
                    // the source: another local variable, unchanged in between
                    let Some(src_token) = single_field(&src) else { continue };
                    let Some(base) = p
                        .locals
                        .iter()
                        .find(|o| o.occurrences.iter().any(|x| x.token == src_token))
                    else {
                        continue;
                    };
                    if std::ptr::eq(base.decl, v.decl)
                        || base.escapes()
                        || base.writes().any(|w| w.statement > wi && w.statement <= ri)
                    {
                        continue;
                    }
                    let ty = ft.decl_type(v.decl);
                    let source_type = ft.decl_type(base.decl);
                    if source_type.is_generic() {
                        continue;
                    }
                    let inline = use_target.descendants().any(|n| n.kind() == K::InlineDecl);
                    if !identical_types(&ty, &source_type)
                        && (inline || !is_reference(&ty) || !is_reference(&source_type))
                    {
                        continue;
                    }
                    let src_text = src_token.text().to_string();
                    let mut edits = vec![
                        delete_statement(text, node_span(declaration)),
                        delete_statement(text, node_span(&p.statements[wi].node)),
                        TextEdit::replace(token_span(&read.token), src_text.clone()),
                    ];
                    for c in &clears {
                        edits.push(delete_statement(text, node_span(&p.statements[c.statement].node)));
                    }
                    let name = &text[v.decl.span.start as usize..v.decl.span.end as usize];
                    found.push((
                        node_span(&p.statements[ri].node),
                        format!("Copy chain via {name}, assign {src_text} directly"),
                        Fix {
                            title: "Assign directly".to_string(),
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

declare_rule!(CopyChain);
