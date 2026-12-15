//! `change_if_to_case`: IF/ELSEIF chains that compare one operand.

use crate::util::{concat_node, concat_tokens, statement_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

static META: Meta = Meta {
    id: "change_if_to_case",
    title: "Change IF to CASE",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Styleguide],
    severity: Severity::Warning,
    description: "Reports `IF … ELSEIF …` chains whose conditions all compare the same operand \
                  with `=`, joined only by `OR`; use `CASE`. Chains on `abap_true` or \
                  `abap_false` are fine.",
    bad_example: "IF l_fcat-fieldname EQ 'FOO'.\nELSEIF l_fcat-fieldname = 'BAR'\n    OR l_fcat-fieldname = 'MOO'.\nENDIF.",
    good_example: "CASE l_fcat-fieldname.\n  WHEN 'FOO'.\n  WHEN 'BAR' OR 'MOO'.\nENDCASE.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "skip_names",
        description: "Regular expressions; an operand matching one (in upper case) is not reported.",
    }],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChangeIfToCase {
    pub skip_names: Vec<String>,
}

static BOOL_IF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i) (abap_true|abap_false)\s*\.").expect("valid"));

fn text_of(e: &SyntaxElement) -> String {
    match e {
        rowan::NodeOrToken::Node(n) => concat_node(n),
        rowan::NodeOrToken::Token(t) => t.text().to_string(),
    }
    .to_ascii_uppercase()
}

/// The `=` comparisons of a condition that has nothing but `=`
/// comparisons joined by `OR`; `None` otherwise.
fn comparisons(cond: &SyntaxNode, out: &mut Vec<(String, String)>) -> Option<()> {
    match cond.kind() {
        K::LogicalExpr => {
            for e in cond.children_with_tokens() {
                match e {
                    rowan::NodeOrToken::Node(n) => comparisons(&n, out)?,
                    rowan::NodeOrToken::Token(t) => {
                        if t.kind() == K::Keyword && !t.text().eq_ignore_ascii_case("OR") {
                            return None;
                        }
                    }
                }
            }
            Some(())
        }
        K::ComparisonExpr => {
            let parts: Vec<SyntaxElement> =
                cond.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect();
            let [left, op, right] = parts.as_slice() else { return None };
            let op = op.as_token()?.text();
            if op != "=" && !op.eq_ignore_ascii_case("EQ") {
                return None;
            }
            out.push((text_of(left), text_of(right)));
            Some(())
        }
        _ => None,
    }
}

impl ChangeIfToCase {
    fn analyze(&self, conds: &[SyntaxNode]) -> bool {
        let mut tuples = Vec::new();
        for c in conds {
            if comparisons(c, &mut tuples).is_none() {
                return false;
            }
        }
        if tuples.len() < 2 {
            return false;
        }
        let (a, b) = (&tuples[0], &tuples[1]);
        let chain = if a.0 == b.0 || a.0 == b.1 {
            &a.0
        } else if a.1 == b.1 || a.1 == b.0 {
            &a.1
        } else {
            return false;
        };
        if self
            .skip_names
            .iter()
            .filter_map(|r| Regex::new(r).ok())
            .any(|r| r.is_match(chain))
        {
            return false;
        }
        tuples.iter().all(|(l, r)| l == chain || r == chain)
    }
}

impl Rule for ChangeIfToCase {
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
        if crate::util::has_syntax_errors(cx) {
            return;
        }
        for block in file.syntax().descendants().filter(|n| n.kind() == K::IfBlock) {
            let Some(if_stmt) = block.children().find_map(Statement::cast).filter(|s| s.kind() == K::IfStmt)
            else {
                continue;
            };
            // abaplint's concatTokens ends with the period
            let mut text = concat_tokens(&if_stmt);
            if if_stmt.period().is_some() && !text.ends_with('.') {
                text.push('.');
            }
            if BOOL_IF.is_match(&text) {
                continue;
            }
            let cond_of = |s: &Statement| s.syntax().children().next();
            let mut conds: Vec<SyntaxNode> = cond_of(&if_stmt).into_iter().collect();
            let mut elseifs = 0;
            for clause in block.children().filter(|n| n.kind() == K::ElseIfClause) {
                elseifs += 1;
                if let Some(c) = clause.children().find_map(Statement::cast).and_then(|s| cond_of(&s)) {
                    conds.push(c);
                }
            }
            if elseifs > 0 && self.analyze(&conds) {
                cx.report(statement_span(&if_stmt), "Change IF to CASE");
            }
        }
    }
}

declare_rule!(ChangeIfToCase);
