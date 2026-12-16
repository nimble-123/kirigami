//! `bound_check_after_create`: `IF r IS BOUND` right after `r` was created.

use crate::flow::{
    FoldCandidate, Predicate, Procedure, fold_findings, fold_if, if_structure, object_supported, plain_move,
    simple_predicate,
};
use crate::rules::single_use_expression_temp::{Checker, tokens_of};
use crate::util::with_file_typer;
use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use kirigami_semantic::info::AttributeLevel;
use kirigami_semantic::symbols::Owner;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "bound_check_after_create",
    title: "Bound check after create",
    group: Group::Other,
    tags: &[Tag::Quickfix],
    severity: Severity::Error,
    description: "Reports `IF r IS BOUND.` and `IF r IS NOT BOUND.` after `CREATE OBJECT r.`, \
                  `r = NEW …( ).` or `DATA(r) = NEW …( ).` in the same block, when `r` is a local \
                  variable whose address is never taken or an attribute (`attr`, `me->attr`, \
                  `local->attr`), `CREATE OBJECT` has no `EXCEPTIONS` and no dynamic type, `NEW` \
                  is not followed by a method call, every statement in between is a direct \
                  statement of the block, a local `r` is not written in between, and for an \
                  attribute nothing in between calls a method, function or form, creates an \
                  object, or writes an attribute of the same name, a field symbol, via `->*` or a \
                  parameter passed by reference. The fix keeps the `IS BOUND` branch, or removes \
                  the `IS NOT BOUND` branch; nothing is reported when a removed branch declares \
                  data used outside of it. Objects with syntax errors and procedures with dynamic \
                  code, `INCLUDE`, test seams, enhancements or native SQL are skipped.",
    bad_example: "CREATE OBJECT lo_log.\nIF lo_log IS BOUND.\n  lo_log->add( 'started' ).\nENDIF.",
    good_example: "CREATE OBJECT lo_log.\nlo_log->add( 'started' ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoundCheckAfterCreate {}

/// `r`, `attr`, `me->attr` or `local->attr`: the local variable and the
/// attribute, in upper case.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RefPath {
    local: Option<usize>,
    attribute: Option<String>,
}

impl Checker<'_, '_, '_> {
    /// An instance attribute of `class` (or its superclasses).
    fn instance_attribute(&self, class: &str, name: &str) -> bool {
        let Some((file, d)) = self.ft.typer.member(class, name, false) else { return false };
        let Owner::Member { class: owner, .. } = &d.owner else { return false };
        let info = self.ft.typer.registry.info(file);
        info.classes
            .iter()
            .filter(|c| c.name.is(owner))
            .flat_map(|c| &c.attributes)
            .chain(info.interfaces.iter().filter(|i| i.name.is(owner)).flat_map(|i| &i.attributes))
            .any(|a| a.name.is(name) && a.level == AttributeLevel::Instance)
    }

    fn own_attribute(&self, name: &str) -> bool {
        let Some((class, _)) = self.method() else { return false };
        self.local_named(name).is_none()
            && !self.parameter(name)
            && self.instance_attribute(&class, name)
    }

    fn local_named(&self, name: &str) -> Option<usize> {
        self.p.locals.iter().position(|v| v.decl.name.eq_ignore_ascii_case(name))
    }

    /// A parameter of the current method.
    fn parameter(&self, name: &str) -> bool {
        let Some((class, method)) = self.method() else { return false };
        self.ft
            .typer
            .method_parameters(&class, &method)
            .is_some_and(|ps| ps.iter().any(|(_, d)| d.name.eq_ignore_ascii_case(name)))
    }

    fn path(&self, node: &SyntaxNode) -> Option<RefPath> {
        if node.kind() == K::InlineDecl {
            let name = node.descendants_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Ident)?;
            let local = self.local_named(name.text())?;
            return (!self.p.locals[local].escapes()).then_some(RefPath {
                local: Some(local),
                attribute: None,
            });
        }
        if node.kind() != K::PathExpr {
            return None;
        }
        let tokens = tokens_of(node);
        match tokens.as_slice() {
            [t] if t.kind() == K::Ident => {
                if let Some(local) = self.local_of(t) {
                    return (!self.p.locals[local].escapes()).then_some(RefPath {
                        local: Some(local),
                        attribute: None,
                    });
                }
                self.own_attribute(t.text()).then(|| RefPath {
                    local: None,
                    attribute: Some(t.text().to_ascii_uppercase()),
                })
            }
            [first, arrow, attr] if first.kind() == K::Ident && arrow.text() == "->" && attr.kind() == K::Ident => {
                let name = attr.text().to_ascii_uppercase();
                if first.text().eq_ignore_ascii_case("me") {
                    let (class, _) = self.method()?;
                    return self.instance_attribute(&class, &name).then_some(RefPath {
                        local: None,
                        attribute: Some(name),
                    });
                }
                let local = self.local_of(first)?;
                if self.p.locals[local].escapes() {
                    return None;
                }
                let Type::ObjectRef(class) = self.ft.decl_type(self.p.locals[local].decl) else { return None };
                self.instance_attribute(&class, &name).then_some(RefPath {
                    local: Some(local),
                    attribute: Some(name),
                })
            }
            _ => None,
        }
    }

    /// The target of `CREATE OBJECT r.` or `r = NEW …( ).`
    fn created_target(&self, statement: &SyntaxNode) -> Option<SyntaxNode> {
        if statement.kind() == K::CreateObjectStmt {
            let stmt = Statement::cast(statement.clone())?;
            if stmt.chain().is_some()
                || statement.descendants_with_tokens().any(|e| {
                    e.as_token()
                        .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("EXCEPTIONS"))
                })
                || statement.descendants().any(|n| n.kind() == K::ParenExpr || n.kind() == K::Dynamic)
            {
                return None;
            }
            return statement.children().find(|n| n.kind() == K::PathExpr);
        }
        let (target, op, source) = plain_move(statement)?;
        let new = source.kind() == K::ConstructorExpr
            && source
                .first_token()
                .is_some_and(|t| t.text().eq_ignore_ascii_case("NEW"));
        (op == "=" && new).then_some(target)
    }

    /// The statement cannot change the reference.
    fn keeps(&self, index: usize, path: &RefPath) -> bool {
        if let Some(l) = path.local
            && self.p.locals[l].writes().any(|w| w.statement == index)
        {
            return false;
        }
        let Some(attribute) = &path.attribute else { return true };
        let node = &self.p.statements[index].node;
        if !self.call_free(node) {
            return false;
        }
        let Some(stmt) = Statement::cast(node.clone()) else { return false };
        let mut targets = crate::util::write_targets(&stmt);
        targets.extend(crate::flow::statement_targets(node));
        for target in targets {
            if target.kind() == K::InlineDecl {
                continue;
            }
            let tokens = tokens_of(&target);
            if tokens.iter().any(|t| t.text().starts_with('<') || t.text() == "*") {
                return false;
            }
            // the last attribute of the chain, or the first field
            let field = match tokens.iter().rposition(|t| t.text() == "->" || t.text() == "=>") {
                Some(i) => tokens.get(i + 1),
                None => tokens.first(),
            };
            let Some(field) = field else { return false };
            let name = field.text().to_ascii_uppercase();
            if &name == attribute {
                return false;
            }
            if let Some(l) = self.local_of(field) {
                if self.p.locals[l].escapes() {
                    return false;
                }
            } else if self.parameter(&name) && !self.value_parameter(&name) {
                return false;
            }
        }
        true
    }

    fn find_create(&self, check: usize, path: &RefPath) -> Option<usize> {
        let block = &self.p.statements[check].block;
        for i in (0..check).rev() {
            let s = &self.p.statements[i];
            if &s.block != block || !s.simple {
                return None;
            }
            let Some(target) = self.created_target(&s.node) else { continue };
            if self.path(&target).as_ref() == Some(path) {
                let between = self.p.straight_between(i, check)?;
                return between.into_iter().all(|j| self.keeps(j, path)).then_some(i);
            }
        }
        None
    }
}

impl Rule for BoundCheckAfterCreate {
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
            let mut out = Vec::new();
            for p in Procedure::all(file, info) {
                if !p.supported {
                    continue;
                }
                let checker = Checker { p: &p, ft, info };
                let mut candidates = Vec::new();
                for (index, s) in p.statements.iter().enumerate() {
                    if s.node.kind() != K::IfStmt {
                        continue;
                    }
                    let Some(Predicate::Bound { left, negated }) = simple_predicate(&s.node) else { continue };
                    let Some(path) = checker.path(&left) else { continue };
                    let Some(create) = checker.find_create(index, &path) else { continue };
                    let Some(structure) = if_structure(&s.node) else { continue };
                    let Some(edits) = fold_if(text, info, &structure, &s.node, !negated) else { continue };
                    let offset = u32::from(p.statements[create].node.text_range().start()) as usize;
                    let line = text[..offset].matches('\n').count() + 1;
                    candidates.push(FoldCandidate {
                        structure,
                        statement: s.node.clone(),
                        message: format!(
                            "{} is always bound, it is created in line {line}",
                            left.text().to_string().trim()
                        ),
                        edits,
                    });
                }
                out.extend(fold_findings(candidates));
            }
            out
        });
        for (span, message, edits) in found {
            match edits {
                Some(edits) => cx.report_with_fix(
                    span,
                    message,
                    Fix {
                        title: "Remove the bound check".to_string(),
                        edits,
                        safe: false,
                    },
                ),
                None => cx.report(span, message),
            }
        }
    }
}

declare_rule!(BoundCheckAfterCreate);

