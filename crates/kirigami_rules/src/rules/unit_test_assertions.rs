//! `unit_test_assertions`: assertions that cannot fail, and `ASSERT` in
//! test classes.

use crate::util::{has_syntax_errors, statement_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxElement, SyntaxKind as K, SyntaxNode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

static META: Meta = Meta {
    id: "unit_test_assertions",
    title: "Unit test assertions",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Checks the code of `FOR TESTING` classes. `cannot_fail`: assertions of \
                  `cl_abap_unit_assert` or `cl_aunit_assert` that pass whatever the code under \
                  test does: `assert_equals` and `assert_equals_float` with the same operand \
                  for `act` and `exp`, `assert_true` with `abap_true` or `'X'`, `assert_false` \
                  with `abap_false`, `space` or `' '`; operands with calls or `NEW` are left \
                  alone. `assert_statement`: the `ASSERT` statement, which ends a test run in a \
                  short dump instead of a failed test.",
    bad_example: "CLASS ltcl_test DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.\n  PRIVATE SECTION.\n    DATA mt_rows TYPE string_table.\n    METHODS test FOR TESTING.\nENDCLASS.\nCLASS ltcl_test IMPLEMENTATION.\n  METHOD test.\n    DATA(lv_count) = lines( mt_rows ).\n    cl_abap_unit_assert=>assert_equals( act = lv_count exp = lv_count ).\n    cl_abap_unit_assert=>assert_true( abap_true ).\n    ASSERT lv_count = 2.\n  ENDMETHOD.\nENDCLASS.",
    good_example: "CLASS ltcl_test DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.\n  PRIVATE SECTION.\n    DATA mt_rows TYPE string_table.\n    METHODS test FOR TESTING.\nENDCLASS.\nCLASS ltcl_test IMPLEMENTATION.\n  METHOD test.\n    DATA(lv_count) = lines( mt_rows ).\n    cl_abap_unit_assert=>assert_equals( act = lv_count exp = 2 ).\n    cl_abap_unit_assert=>assert_true( xsdbool( lv_count > 0 ) ).\n  ENDMETHOD.\nENDCLASS.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "cannot_fail", description: "Report assertions that cannot fail (default true)." },
        OptionDoc { name: "assert_statement", description: "Report `ASSERT` in test classes (default true)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnitTestAssertions {
    pub cannot_fail: bool,
    pub assert_statement: bool,
}

impl Default for UnitTestAssertions {
    fn default() -> Self {
        UnitTestAssertions {
            cannot_fail: true,
            assert_statement: true,
        }
    }
}

const ASSERT_CLASSES: &[&str] = &["CL_ABAP_UNIT_ASSERT", "CL_AUNIT_ASSERT"];

/// The elements of an actual parameter, after `=` or alone.
type Operand = Vec<SyntaxElement>;

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens().filter(|e| !e.kind().is_trivia()).collect()
}

fn normalized(operand: &Operand) -> String {
    let mut words = Vec::new();
    for e in operand {
        let tokens: Vec<_> = match e {
            rowan::NodeOrToken::Token(t) => vec![t.clone()],
            rowan::NodeOrToken::Node(n) => n.descendants_with_tokens().filter_map(|e| e.into_token()).collect(),
        };
        for t in tokens.into_iter().filter(|t| !t.kind().is_trivia()) {
            let keep = matches!(
                t.kind(),
                K::CharLiteral | K::StringLiteral | K::TemplateFull | K::TemplateHead | K::TemplateMiddle | K::TemplateTail
            );
            words.push(if keep { t.text().to_string() } else { t.text().to_uppercase() });
        }
    }
    words.join(" ")
}

fn has_call(operand: &Operand) -> bool {
    operand.iter().any(|e| match e {
        rowan::NodeOrToken::Node(n) => n.descendants().any(|d| {
            d.kind() == K::ArgList
                || (d.kind() == K::ConstructorExpr
                    && d.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case("NEW")))
        }),
        rowan::NodeOrToken::Token(_) => false,
    })
}

/// The exporting parameters of a list: `name = value` pairs, upper case.
fn named(list: &SyntaxNode, map: &mut HashMap<String, Operand>) {
    let mut exporting = list.kind() == K::ArgList;
    for e in significant(list) {
        match &e {
            rowan::NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                exporting = t.text().eq_ignore_ascii_case("EXPORTING");
            }
            rowan::NodeOrToken::Node(n) if n.kind() == K::ParamGroup => named(n, map),
            rowan::NodeOrToken::Node(n) if n.kind() == K::NamedArg && exporting => {
                let parts = significant(n);
                let Some(eq) = parts.iter().position(|p| p.kind() == K::Operator) else { continue };
                let name = match &parts[0] {
                    rowan::NodeOrToken::Node(n) => n.text().to_string(),
                    rowan::NodeOrToken::Token(t) => t.text().to_string(),
                };
                map.insert(name.to_uppercase(), parts[eq + 1..].to_vec());
            }
            _ => {}
        }
    }
}

/// An assertion call: the method and the exporting parameters by name.
fn assert_call(stmt: &Statement) -> Option<(String, HashMap<String, Operand>)> {
    let node = stmt.syntax();
    let path = node.children().find(|n| n.kind() == K::PathExpr)?;
    let parts = significant(&path);
    let words: Vec<&SyntaxElement> = parts.iter().filter(|p| p.kind() != K::ArgList).collect();
    let args = parts.iter().find_map(|p| p.as_node().filter(|n| n.kind() == K::ArgList).cloned());
    let [class, selector, method] = words.as_slice() else { return None };
    if selector.as_token().is_none_or(|t| t.text() != "=>") {
        return None;
    }
    let class = class.as_token()?.text().to_uppercase();
    let method = method.as_token()?.text().to_uppercase();
    if !ASSERT_CLASSES.contains(&class.as_str()) {
        return None;
    }
    let mut map = HashMap::new();
    match stmt.kind() {
        K::CallStmt => {
            let args = args?;
            single(&args, &mut map);
            named(&args, &mut map);
        }
        K::CallMethodStmt => {
            if let Some(args) = &args {
                single(args, &mut map);
                named(args, &mut map);
            } else {
                for group in node.children().filter(|n| n.kind() == K::ParamGroup) {
                    named(&group, &mut map);
                }
            }
        }
        _ => return None,
    }
    Some((method, map))
}

/// Only the preferred parameter given: for these assertions `act`.
fn single(args: &SyntaxNode, map: &mut HashMap<String, Operand>) {
    let inner: Vec<SyntaxElement> = significant(args)
        .into_iter()
        .filter(|e| !matches!(e.kind(), K::LParen | K::RParen))
        .collect();
    if !inner.is_empty() && inner.iter().all(|e| !matches!(e.kind(), K::NamedArg | K::ParamGroup)) {
        map.insert("ACT".to_string(), inner);
    }
}

fn cannot_fail(stmt: &Statement) -> Option<&'static str> {
    let (method, params) = assert_call(stmt)?;
    match method.as_str() {
        "ASSERT_EQUALS" | "ASSERT_EQUALS_FLOAT" => {
            let (act, exp) = (params.get("ACT")?, params.get("EXP")?);
            (!has_call(act) && !has_call(exp) && normalized(act) == normalized(exp))
                .then_some("Assertion cannot fail, act and exp are the same")
        }
        "ASSERT_TRUE" => {
            let value = normalized(params.get("ACT")?);
            (value == "ABAP_TRUE" || value == "'X'").then_some("Assertion cannot fail, act is abap_true")
        }
        "ASSERT_FALSE" => {
            let value = normalized(params.get("ACT")?);
            matches!(value.as_str(), "ABAP_FALSE" | "SPACE" | "''" | "' '")
                .then_some("Assertion cannot fail, act is abap_false")
        }
        _ => None,
    }
}

impl Rule for UnitTestAssertions {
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
        let registry = cx.registry;
        let Some(object) = registry.object_of(cx.file.id) else { return };
        let tests: HashSet<String> = registry
            .files_of(object)
            .flat_map(|(_, i)| i.classes.iter())
            .filter(|c| c.for_testing)
            .map(|c| c.name.name.to_uppercase())
            .collect();
        if tests.is_empty() {
            return;
        }
        let mut out = Vec::new();
        for block in file.syntax().descendants().filter(|n| n.kind() == K::ClassImplementationBlock) {
            let name = block
                .children()
                .find(|n| n.kind() == K::ClassImplementationStmt)
                .and_then(|s| s.children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == K::Ident))
                .map(|t| t.text().to_uppercase());
            if name.is_none_or(|n| !tests.contains(&n)) {
                continue;
            }
            for stmt in block.descendants().filter_map(Statement::cast) {
                if self.assert_statement && stmt.kind() == K::AssertStmt {
                    out.push((statement_span(&stmt), "Use cl_abap_unit_assert instead of ASSERT in a test class"));
                } else if self.cannot_fail
                    && matches!(stmt.kind(), K::CallStmt | K::CallMethodStmt)
                    && let Some(message) = cannot_fail(&stmt)
                {
                    out.push((statement_span(&stmt), message));
                }
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(UnitTestAssertions);
