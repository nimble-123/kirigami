//! `forbidden_kernel_write`: `WRITE '@KERNEL …'` only in allowed objects.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

static META: Meta = Meta {
    id: "forbidden_kernel_write",
    title: "Forbidden WRITE '@KERNEL'",
    group: Group::Security,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Restricts WRITE '@KERNEL …', the native JavaScript of the abaplint transpiler, to the \
                  objects in `allow`. An empty list, the default, allows every object.",
    bad_example: "WRITE '@KERNEL console.log(1);'.",
    good_example: "WRITE 'hello'.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow",
        description: "Patterns of object names that may use WRITE '@KERNEL' (default empty: all).",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenKernelWrite {
    pub allow: Vec<String>,
    #[serde(skip)]
    compiled: Compiled,
}

#[derive(Debug, Default)]
struct Compiled(OnceLock<Vec<Regex>>);

impl Clone for Compiled {
    fn clone(&self) -> Compiled {
        Compiled::default()
    }
}

impl Rule for ForbiddenKernelWrite {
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
        if self.allow.is_empty() {
            return;
        }
        let Some(object) = cx.registry.object_of(cx.file.id) else { return };
        let name = cx.registry.object(object).name.clone();
        let allow = self.compiled.0.get_or_init(|| self.allow.iter().filter_map(|a| Regex::new(a).ok()).collect());
        if allow.iter().any(|a| a.is_match(&name)) {
            return;
        }
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            if stmt.syntax().kind() != K::WriteStmt {
                continue;
            }
            let kernel = stmt
                .tokens()
                .get(1)
                .is_some_and(|t| t.text().starts_with("'@KERNEL "));
            if kernel {
                cx.report(statement_span(&stmt), format!("WRITE '@KERNEL' not allowed in {name}"));
            }
        }
    }
}

declare_rule!(ForbiddenKernelWrite);
