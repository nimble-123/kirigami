//! `forbidden_statement`: statements the configuration forbids.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "forbidden_statement",
    title: "Forbidden Statement",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports the statements listed in `statements`, given by name like \
                  abaplint's statement classes, case-insensitive, without spaces, underscores \
                  and dashes: \"READ TABLE\", \"ReadTable\" and \"read_table\" are the same. \
                  Some keywords are split, as `InsertInternal` and `InsertDatabase`. Each part of \
                  a chained statement counts on its own.",
    bad_example: "* with statements = [\"READ TABLE\"]\nREAD TABLE items INDEX 1 INTO item.",
    good_example: "* with statements = [\"READ TABLE\"]\nitem = items[ 1 ].",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "statements",
        description: "The forbidden statements by name.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ForbiddenStatement {
    pub statements: Vec<String>,
}

pub(crate) fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .collect::<String>()
        .to_ascii_lowercase()
}

/// abaplint's statement names that kirigami spells differently.
const ALIASES: &[(&str, &[&str])] = &[
    ("move", &["move", "assignment"]),
    ("call", &["call", "callmethod"]),
    ("methodimplementation", &["method"]),
    ("methoddef", &["methods", "classmethods"]),
    ("interfacedef", &["interfaces"]),
    ("type", &["types"]),
    ("constant", &["constants"]),
    ("static", &["statics"]),
    ("parameter", &["parameters"]),
    ("selectoption", &["selectoptions"]),
    ("functionmodule", &["function"]),
    ("event", &["events"]),
];

/// Whether an abaplint statement name (normalized) names the statement kind.
pub(crate) fn names_kind(entry: &str, kind: K) -> bool {
    let debug = format!("{kind:?}");
    let name = normalize(debug.strip_suffix("Stmt").unwrap_or(&debug));
    entry == name
        || ALIASES
            .iter()
            .any(|(alias, kinds)| *alias == entry && kinds.contains(&name.as_str()))
}

impl ForbiddenStatement {
    /// The configured spelling that forbids the statement kind, if any.
    fn forbidden(&self, kind: K) -> Option<&str> {
        self.statements
            .iter()
            .map(String::as_str)
            .find(|entry| names_kind(&normalize(entry), kind))
    }
}

impl Rule for ForbiddenStatement {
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
        if self.statements.is_empty() {
            return;
        }
        let mut out = Vec::new();
        for stmt in file.syntax().descendants().filter(|n| n.kind().is_statement()).filter_map(Statement::cast) {
            if let Some(name) = self.forbidden(stmt.kind()) {
                out.push((statement_span(&stmt), format!("Statement \"{}\" is forbidden", name.trim())));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(ForbiddenStatement);
