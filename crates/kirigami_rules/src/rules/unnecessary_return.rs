//! `unnecessary_return`: `RETURN` at the end of a procedure.

use crate::util::{StreamItem, delete_statement, has_syntax_errors, node_span, statement_span, statement_stream};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::SyntaxNode;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unnecessary_return",
    title: "Unnecessary RETURN",
    group: Group::Other,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports a `RETURN` right before `ENDMETHOD`, `ENDFORM` or `ENDFUNCTION`, also \
                  one right before an `ENDIF` that ends the procedure. The fix removes it.",
    bad_example: "FORM hello1.\n  WRITE 'world'.\n  RETURN.\nENDFORM.\nFORM foo.\n  IF 1 = 2.\n    RETURN.\n  ENDIF.\nENDFORM.",
    good_example: "FORM hello2.\n  WRITE 'world'.\nENDFORM.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_empty",
        description: "Allow a procedure that holds nothing but `RETURN`.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnnecessaryReturn {
    pub allow_empty: bool,
}

/// A plain `RETURN.`, not chained and without a value.
fn plain_return(item: Option<&StreamItem>) -> Option<&SyntaxNode> {
    match item {
        Some(StreamItem::Statement(n)) if n.kind() == K::ReturnStmt => {
            let parts = n.children_with_tokens().filter(|e| !e.kind().is_trivia()).count();
            let chained = n.parent().is_some_and(|p| p.kind() == K::ChainStmt);
            (parts == 2 && !chained).then_some(n)
        }
        _ => None,
    }
}

impl Rule for UnnecessaryReturn {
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
        if has_syntax_errors(cx) {
            return;
        }
        let items = statement_stream(file.syntax());
        let mut out = Vec::new();
        let mut counter = 0;
        for (i, item) in items.iter().enumerate() {
            let kind = match item {
                StreamItem::Statement(n) => Some(n.kind()),
                StreamItem::Comment(_) => None,
            };
            if matches!(kind, Some(K::MethodStmt | K::FormStmt | K::FunctionStmt)) {
                counter = 0;
                continue;
            }
            if kind.is_some() {
                counter += 1;
            }
            if !matches!(kind, Some(K::EndMethodStmt | K::EndFormStmt | K::EndFunctionStmt)) {
                continue;
            }
            let prev = i.checked_sub(1).and_then(|p| items.get(p));
            if let Some(ret) = plain_return(prev)
                && !(self.allow_empty && counter == 2)
            {
                out.push(ret.clone());
            }
            let prevprev = i.checked_sub(2).and_then(|p| items.get(p));
            let endif = matches!(prev, Some(StreamItem::Statement(n)) if n.kind() == K::EndIfStmt);
            if endif && let Some(ret) = plain_return(prevprev) {
                out.push(ret.clone());
            }
        }
        for node in out {
            let Some(stmt) = Statement::cast(node.clone()) else { continue };
            let edit = delete_statement(cx.text(), node_span(&node));
            cx.report_with_fix(statement_span(&stmt), "Unnecessary RETURN", Fix::safe("Remove RETURN", vec![edit]));
        }
    }
}

declare_rule!(UnnecessaryReturn);
