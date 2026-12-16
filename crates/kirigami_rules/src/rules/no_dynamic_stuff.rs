//! `no_dynamic_stuff`: dynamic calls and other dynamic language constructs.

use crate::util::{concat_upper, statement_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "no_dynamic_stuff",
    title: "No dynamic stuff",
    group: Group::Security,
    tags: &[Tag::SingleFile],
    severity: Severity::Error,
    description: "Reports dynamic method calls, `CALL FUNCTION`, `CALL TRANSACTION` and \
                  `CALL TRANSFORMATION`, `CALL DATABASE PROCEDURE`, dynamic `PERFORM`, `SUBMIT`, \
                  `CREATE OBJECT`, `CREATE DATA`, `GET BADI`, `ASSIGN`, `EXPORT`, `IMPORT` and \
                  dynamic internal table access. Dynamic tokens with a literal are reported too. \
                  With the cloud language version, also the old variant of the dynamic `ASSIGN` \
                  with a path given as text. Dynamic SQL is reported by `dangerous_statement`.",
    bad_example: "CALL METHOD (lv_class)=>(lv_method).\nCALL FUNCTION lv_function_module.\nASSIGN (lv_name) TO <fs>.",
    good_example: "cl_class=>method( ).\nCALL FUNCTION 'ZFOO'.\nASSIGN foo TO <fs>.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "call_method", description: "Dynamic method calls, `SET HANDLER` and `CALL BADI`." },
        OptionDoc { name: "call_function", description: "`CALL FUNCTION` with a name that is not a literal." },
        OptionDoc { name: "call_database_procedure", description: "`CALL DATABASE PROCEDURE`." },
        OptionDoc { name: "call_transformation", description: "Dynamic `CALL TRANSFORMATION`." },
        OptionDoc { name: "call_transaction", description: "`CALL TRANSACTION` with a code that is not a literal." },
        OptionDoc { name: "perform", description: "Dynamic `PERFORM`." },
        OptionDoc { name: "submit", description: "Dynamic `SUBMIT`." },
        OptionDoc { name: "create_object", description: "Dynamic `CREATE OBJECT`." },
        OptionDoc { name: "create_data", description: "Dynamic `CREATE DATA`." },
        OptionDoc { name: "get_badi", description: "Dynamic `GET BADI`." },
        OptionDoc { name: "assign", description: "Dynamic `ASSIGN`, also `ASSIGN COMPONENT`." },
        OptionDoc { name: "internal_table", description: "Dynamic `WHERE`, keys, `SORT BY` and `TRANSPORTING`." },
        OptionDoc { name: "export_import", description: "Dynamic `EXPORT` and `IMPORT`." },
        OptionDoc {
            name: "assign_old_variant_cloud",
            description: "With the cloud language version: `ASSIGN (name)` with a path given as text, also when `assign` is off.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoDynamicStuff {
    pub call_method: bool,
    pub call_function: bool,
    pub call_database_procedure: bool,
    pub call_transformation: bool,
    pub call_transaction: bool,
    pub perform: bool,
    pub submit: bool,
    pub create_object: bool,
    pub create_data: bool,
    pub get_badi: bool,
    pub assign: bool,
    pub internal_table: bool,
    pub export_import: bool,
    pub assign_old_variant_cloud: bool,
}

impl Default for NoDynamicStuff {
    fn default() -> Self {
        NoDynamicStuff {
            call_method: true,
            call_function: true,
            call_database_procedure: true,
            call_transformation: true,
            call_transaction: true,
            perform: true,
            submit: true,
            create_object: true,
            create_data: true,
            get_badi: true,
            assign: true,
            internal_table: true,
            export_import: true,
            assign_old_variant_cloud: true,
        }
    }
}

/// `x->(name)` the parser reads as the identifier `x->` and a parenthesized
/// offset: a dynamic component.
fn dynamic_gap(path: &SyntaxNode) -> bool {
    let parts: Vec<_> = path.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    parts.windows(2).any(|w| {
        w[0].as_token().is_some_and(|t| {
            let s = t.text();
            t.kind() == K::Ident && (s.ends_with("->") || s.ends_with("=>"))
        }) && w[1].as_node().is_some_and(|n| n.kind() == K::OffsetLength)
    })
}

fn has_dynamic(node: &SyntaxNode) -> bool {
    node.descendants().any(|d| {
        d.kind() == K::Dynamic
            || (d.kind() == K::PathExpr && dynamic_gap(&d))
            // `WHERE (cond)`: a condition in a variable
            || (d.kind() == K::ParenExpr
                && d.children().all(|c| matches!(c.kind(), K::PathExpr | K::Literal))
                && d.prev_sibling_or_token()
                    .and_then(|p| if p.kind().is_trivia() { p.prev_sibling_or_token() } else { Some(p) })
                    .and_then(|p| p.into_token())
                    .is_some_and(|t| t.text().eq_ignore_ascii_case("WHERE")))
            // a statement the parser does not know, with a parenthesized name
            || (d.kind() == K::Error
                && d.children_with_tokens().filter_map(|e| e.into_token()).any(|t| t.text() == "("))
    })
}

/// The method name of a call, `SET HANDLER` or `CALL BADI` is dynamic.
fn dynamic_method_source(node: &SyntaxNode) -> bool {
    if !matches!(node.kind(), K::CallStmt | K::CallMethodStmt | K::SetHandlerStmt | K::CallBadiStmt) {
        return false;
    }
    node.children()
        .filter(|c| c.kind() == K::PathExpr)
        .any(|p| p.children().any(|c| c.kind() == K::Dynamic) || dynamic_gap(&p))
}

/// The operand after the keywords, is not a literal.
fn not_literal(node: Option<SyntaxNode>) -> bool {
    node.is_some_and(|n| n.kind() != K::Literal)
}

fn after_keywords(node: &SyntaxNode, count: usize) -> Option<SyntaxNode> {
    let parts: Vec<_> = node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    parts.get(count)?.as_node().cloned()
}

impl NoDynamicStuff {
    fn check(&self, node: &SyntaxNode, words: &str) -> Option<&'static str> {
        if self.call_method && dynamic_method_source(node) {
            return Some("method call");
        }
        if words.starts_with("CALL DATABASE PROCEDURE") {
            return self.call_database_procedure.then_some("CALL DATABASE PROCEDURE");
        }
        let dynamic = || has_dynamic(node);
        match node.kind() {
            K::CallFunctionStmt => (self.call_function && not_literal(after_keywords(node, 2))).then_some("CALL FUNCTION"),
            K::CallTransformationStmt => (self.call_transformation && dynamic()).then_some("CALL TRANSFORMATION"),
            K::CallTransactionStmt => {
                (self.call_transaction && not_literal(after_keywords(node, 2))).then_some("CALL TRANSACTION")
            }
            K::PerformStmt => (self.perform && dynamic()).then_some("PERFORM"),
            K::SubmitStmt => (self.submit && dynamic()).then_some("SUBMIT"),
            K::CreateObjectStmt => (self.create_object && dynamic()).then_some("CREATE OBJECT"),
            K::CreateDataStmt => (self.create_data && dynamic()).then_some("CREATE DATA"),
            K::GetBadiStmt => (self.get_badi && dynamic()).then_some("GET BADI"),
            K::AssignStmt => {
                let component = node
                    .children_with_tokens()
                    .filter(|e| !e.kind().is_trivia())
                    .skip_while(|e| !e.as_token().is_some_and(|t| t.text().eq_ignore_ascii_case("COMPONENT")))
                    .nth(1)
                    .and_then(|e| e.into_node());
                let dynamic_component = component.is_some_and(|c| c.kind() != K::Literal);
                (self.assign && (dynamic() || dynamic_component)).then_some("ASSIGN")
            }
            K::ExportStmt => (self.export_import && dynamic()).then_some("EXPORT"),
            K::ImportStmt => (self.export_import && dynamic()).then_some("IMPORT"),
            // `MODIFY x FROM y` without addition changes the database
            K::ModifyInternalStmt if crate::util::is_plain_modify_from(node) => None,
            K::AtStmt
            | K::DeleteInternalStmt
            | K::InsertInternalStmt
            | K::LoopStmt
            | K::ModifyInternalStmt
            | K::ReadTableStmt
            | K::SortStmt => (self.internal_table && dynamic()).then_some("internal table access"),
            _ => None,
        }
    }
}

/// `ASSIGN (name)` with a literal or constant holding a path: the text.
fn old_variant_path(node: &SyntaxNode, cx: &Context<'_>) -> Option<String> {
    if node.kind() != K::AssignStmt {
        return None;
    }
    let source = node.children().next().filter(|c| c.kind() == K::PathExpr)?;
    let children: Vec<_> = source.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
    let [NodeOrToken::Node(dynamic)] = children.as_slice() else { return None };
    if dynamic.kind() != K::Dynamic {
        return None;
    }
    let inner: Vec<_> = dynamic
        .children_with_tokens()
        .filter(|e| !e.kind().is_trivia() && !matches!(e.kind(), K::LParen | K::RParen))
        .collect();
    let text = match inner.as_slice() {
        [NodeOrToken::Token(t)] if matches!(t.kind(), K::CharLiteral | K::StringLiteral) => t.text().to_string(),
        [NodeOrToken::Node(n)] if n.kind() == K::Literal => n.text().to_string().trim().to_string(),
        [NodeOrToken::Token(t)] if t.kind() == K::Ident => constant_value(cx, t.text())?,
        [NodeOrToken::Node(n)] if n.kind() == K::PathExpr => {
            let t = n.first_token()?;
            if n.text().to_string().trim() != t.text() {
                return None;
            }
            constant_value(cx, t.text())?
        }
        _ => return None,
    };
    (text.contains("->") || text.contains("=>") || text.contains('-')).then_some(text)
}

/// The value of a constant of the file outside classes.
fn constant_value(cx: &Context<'_>, name: &str) -> Option<String> {
    let info = cx.registry.info(cx.file.id);
    let d = info.symbols.decls.iter().find(|d| {
        d.name.eq_ignore_ascii_case(name) && d.kind == kirigami_semantic::symbols::DeclKind::Constant
    })?;
    let text = cx.text();
    // the token after VALUE in the declaration
    let rest = &text[d.span.end as usize..];
    let end = rest.find('.')?;
    let decl = &rest[..end];
    let upper = decl.to_ascii_uppercase();
    let at = upper.find("VALUE")?;
    let value = decl[at + 5..].trim();
    let quote = value.chars().next()?;
    if quote != '\'' && quote != '`' {
        return None;
    }
    let close = value[1..].find(quote)? + 1;
    Some(value[1..close].to_string())
}

impl Rule for NoDynamicStuff {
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
        let cloud = cx.settings.cloud && self.assign_old_variant_cloud;
        let mut found = Vec::new();
        for stmt in file.statements() {
            let node = stmt.syntax();
            if cloud && let Some(path) = old_variant_path(node, cx) {
                found.push((
                    statement_span(&stmt),
                    format!(
                        "Old variant of dynamic ASSIGN, path {path} given as text should not be used in ABAP for Cloud Development, \
                         use oref->(attr), struc-(comp), class=>(attr) or dref->* instead"
                    ),
                ));
                continue;
            }
            let words = concat_upper(&stmt);
            if let Some(what) = self.check(node, &words) {
                found.push((statement_span(&stmt), format!("Dynamic {what}")));
            }
        }
        for (span, message) in found {
            cx.report(span, message);
        }
    }
}

declare_rule!(NoDynamicStuff);

