//! `unhandled_classic_exception`: calls of methods and function modules
//! with classic exceptions that do not handle them.

use crate::util::{token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::NodeOrToken;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_parser::abap::{SyntaxElement, SyntaxNode, SyntaxToken};
use kirigami_semantic::exprtype::{FileTyper, place_of};
use kirigami_semantic::info::MethodDef;
use kirigami_semantic::symbols::Context as Scope;
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "unhandled_classic_exception",
    title: "Unhandled classic exceptions",
    group: Group::Other,
    tags: &[],
    severity: Severity::Warning,
    description: "Reports calls of methods and function modules with classic exceptions \
                  (`EXCEPTIONS`) that do not handle them: a call without `EXCEPTIONS`, and an \
                  `EXCEPTIONS` list without `OTHERS` that misses exceptions of the callee (with \
                  `DESTINATION` also `SYSTEM_FAILURE` and `COMMUNICATION_FAILURE`). An unhandled \
                  classic exception ends in a runtime error. Calls with `EXCEPTION-TABLE` and \
                  asynchronous calls of function modules are not checked.",
    bad_example: "CALL FUNCTION 'Z_READ' EXPORTING iv_id = lv_id.",
    good_example: "CALL FUNCTION 'Z_READ' EXPORTING iv_id = lv_id EXCEPTIONS not_found = 1 OTHERS = 2.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "missing_others",
            description: "Report an EXCEPTIONS list without OTHERS that misses exceptions of the callee (default true).",
        },
        OptionDoc {
            name: "missing_exceptions",
            description: "Report a call without EXCEPTIONS of a callee with classic exceptions (default true).",
        },
        OptionDoc {
            name: "allow_literal_arguments",
            description: "With missing_exceptions, allow method calls whose arguments are all literals or me (default true).",
        },
        OptionDoc {
            name: "missing_error_message",
            description: "Report CALL FUNCTION without error_message in its EXCEPTIONS (default false).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnhandledClassicException {
    pub missing_others: bool,
    pub missing_exceptions: bool,
    pub allow_literal_arguments: bool,
    pub missing_error_message: bool,
}

impl Default for UnhandledClassicException {
    fn default() -> Self {
        UnhandledClassicException {
            missing_others: true,
            missing_exceptions: true,
            allow_literal_arguments: true,
            missing_error_message: false,
        }
    }
}

struct Callee {
    name: String,
    exceptions: Vec<String>,
}

/// The `EXCEPTIONS` part of a call: its keyword and the names listed.
struct ExceptionList {
    keyword: SyntaxToken,
    names: Vec<String>,
}

fn significant(node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !e.kind().is_trivia())
        .collect()
}

fn keyword(e: &SyntaxElement, word: &str) -> bool {
    e.as_token()
        .is_some_and(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case(word))
}

/// The name of a `NamedArg` (`name = value`), in upper case.
fn arg_name(arg: &SyntaxNode) -> Option<String> {
    match significant(arg).first()? {
        NodeOrToken::Token(t) => Some(t.text().to_ascii_uppercase()),
        NodeOrToken::Node(n) => Some(n.text().to_string().trim().to_ascii_uppercase()),
    }
}

/// The `EXCEPTIONS` list among the children of a node (a statement, an
/// argument list or a parameter group).
fn exception_list(node: &SyntaxNode) -> Option<ExceptionList> {
    // in a parameter group
    for g in node.children().filter(|c| c.kind() == K::ParamGroup) {
        if let Some(l) = exception_list(&g) {
            return Some(l);
        }
    }
    let parts = significant(node);
    let i = parts.iter().position(|e| keyword(e, "EXCEPTIONS"))?;
    let keyword = parts[i].as_token()?.clone();
    let mut names = Vec::new();
    for e in &parts[i + 1..] {
        match e {
            NodeOrToken::Node(n) if n.kind() == K::NamedArg => names.extend(arg_name(n)),
            NodeOrToken::Token(t) if t.kind() == K::Keyword => break,
            _ => {}
        }
    }
    Some(ExceptionList { keyword, names })
}

fn has_word(node: &SyntaxNode, word: &str) -> bool {
    significant(node).iter().any(|e| keyword(e, word))
        || node
            .children()
            .filter(|c| c.kind() == K::ParamGroup)
            .any(|g| has_word(&g, word))
}

/// Whether all arguments of a call are literals or `me`, and there is at
/// least one.
fn only_literals(node: Option<&SyntaxNode>) -> bool {
    let Some(node) = node else { return false };
    let mut values: Vec<SyntaxElement> = Vec::new();
    fn collect(n: &SyntaxNode, values: &mut Vec<SyntaxElement>) {
        let mut in_exceptions = false;
        for e in n.children_with_tokens().filter(|e| !e.kind().is_trivia()) {
            match &e {
                NodeOrToken::Token(t) if t.kind() == K::Keyword => {
                    // only the sources count: IMPORTING, CHANGING,
                    // RECEIVING and TABLES take targets
                    in_exceptions = matches!(
                        t.text().to_ascii_uppercase().as_str(),
                        "EXCEPTIONS" | "IMPORTING" | "CHANGING" | "RECEIVING" | "TABLES"
                    );
                }
                NodeOrToken::Token(t) if matches!(t.kind(), K::LParen | K::RParen) => {}
                NodeOrToken::Node(c) if c.kind() == K::ParamGroup => collect(c, values),
                NodeOrToken::Node(c) if c.kind() == K::NamedArg => {
                    if !in_exceptions {
                        let parts = significant(c);
                        if let Some(eq) = parts.iter().position(|p| p.as_token().is_some_and(|t| t.text() == "=")) {
                            values.extend(parts.into_iter().skip(eq + 1));
                        }
                    }
                }
                _ if !in_exceptions => values.push(e.clone()),
                _ => {}
            }
        }
    }
    collect(node, &mut values);
    if values.is_empty() {
        return false;
    }
    values.iter().all(|v| match v {
        NodeOrToken::Node(n) if n.kind() == K::Literal => true,
        NodeOrToken::Node(n) if n.kind() == K::PathExpr => n.text().to_string().trim().eq_ignore_ascii_case("me"),
        NodeOrToken::Token(t) => matches!(t.kind(), K::Number | K::CharLiteral | K::StringLiteral),
        _ => false,
    }) && !values.iter().any(|v| {
        v.as_node()
            .is_some_and(|n| n.descendants().any(|d| d.kind() == K::ArgList))
    })
}

impl UnhandledClassicException {
    #[allow(clippy::too_many_arguments)]
    fn check_call(
        &self,
        token: &SyntaxToken,
        callee: Option<Callee>,
        list: Option<ExceptionList>,
        exception_table: bool,
        destination: bool,
        literals: bool,
        out: &mut Vec<(Span, String)>,
    ) {
        if exception_table {
            return;
        }
        let Some(list) = list else {
            let Some(callee) = callee else { return };
            if !self.missing_exceptions || callee.exceptions.is_empty() || (self.allow_literal_arguments && literals) {
                return;
            }
            out.push((
                token_span(token),
                format!(
                    "Classic exceptions of \"{}\" not handled: {}, call it with EXCEPTIONS",
                    callee.name,
                    callee.exceptions.join(", ")
                ),
            ));
            return;
        };
        if !self.missing_others || list.names.iter().any(|n| n == "OTHERS") {
            return;
        }
        let position = token_span(&list.keyword);
        let Some(callee) = callee else {
            out.push((
                position,
                "EXCEPTIONS without OTHERS, an exception that is not listed ends in a runtime error".into(),
            ));
            return;
        };
        let mut expected = callee.exceptions.clone();
        if destination {
            expected.push("SYSTEM_FAILURE".into());
            expected.push("COMMUNICATION_FAILURE".into());
        }
        let missing: Vec<_> = expected.into_iter().filter(|e| !list.names.contains(e)).collect();
        if missing.is_empty() {
            return;
        }
        out.push((position, format!("EXCEPTIONS without OTHERS, not mapped: {}", missing.join(", "))));
    }
}

fn method_callee(def: MethodDef) -> Callee {
    Callee {
        name: def.name.name.clone(),
        exceptions: def.exceptions.iter().map(|e| e.to_ascii_uppercase()).collect(),
    }
}

/// The method a call in a path refers to: the name at `i`.
fn resolve(ft: &FileTyper<'_, '_>, path: &SyntaxNode, parts: &[SyntaxElement], i: usize) -> Option<MethodDef> {
    let typer = ft.typer;
    let mut method = parts[i].as_token()?.text().to_ascii_uppercase();
    let mut j = i;
    if j >= 2
        && let (Some(NodeOrToken::Token(tilde)), Some(NodeOrToken::Token(intf))) = (parts.get(j - 1), parts.get(j - 2))
        && tilde.text() == "~"
        && intf.kind() == K::Ident
    {
        method = format!("{}~{method}", intf.text().to_ascii_uppercase());
        j -= 2;
    }
    if j == 0 {
        return match place_of(path).context {
            Scope::Class(c) => typer.method_def(&c, &method).map(|(_, m)| m),
            _ => None,
        };
    }
    match parts.get(j - 1)?.as_token()?.text() {
        "->" => match ft.path_prefix_type(path, j - 1) {
            Type::ObjectRef(c) => typer.method_def(&c, &method).map(|(_, m)| m),
            _ => None,
        },
        "=>" if j == 2 => {
            let class = parts.first()?.as_token()?.text().to_ascii_uppercase();
            typer.method_def(&class, &method).map(|(_, m)| m)
        }
        _ => None,
    }
}

impl Rule for UnhandledClassicException {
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
        let registry = cx.registry;
        if cx.file.name.is_some_and(|n| n.object_type == "INTF") || registry.info(cx.file.id).syntax_errors {
            return;
        }
        // the callee and whether it has class-based exceptions
        let function_module = |name: &str| -> Option<(Callee, bool)> {
            for o in registry.objects().iter().enumerate().filter(|(_, o)| o.object_type == "FUGR") {
                for (_, info) in registry.files_of(o.0) {
                    if let Some(m) = info.function_modules.iter().find(|m| m.name.eq_ignore_ascii_case(name)) {
                        let callee = Callee {
                            name: m.name.clone(),
                            exceptions: if m.class_based {
                                Vec::new()
                            } else {
                                m.exceptions.iter().map(|e| e.to_ascii_uppercase()).collect()
                            },
                        };
                        return Some((callee, m.class_based));
                    }
                }
            }
            None
        };
        let out = with_file_typer(cx, file, |ft| {
            let mut out = Vec::new();
            for node in file.syntax().descendants() {
                match node.kind() {
                    K::CallFunctionStmt => {
                        if ["STARTING", "UPDATE", "BACKGROUND"].iter().any(|w| has_word(&node, w)) {
                            continue;
                        }
                        let parts = significant(&node);
                        let Some(name_node) = parts.iter().skip(2).find_map(|e| e.as_node().cloned()) else {
                            continue;
                        };
                        let found = if name_node.kind() == K::Literal {
                            let name = name_node.text().to_string().trim().replace(['\'', '`'], "");
                            function_module(&name)
                        } else {
                            None
                        };
                        let class_based = found.as_ref().is_some_and(|f| f.1);
                        let callee = found.map(|f| f.0);
                        let Some(first) = name_node
                            .descendants_with_tokens()
                            .filter_map(NodeOrToken::into_token)
                            .find(|t| !t.kind().is_trivia())
                        else {
                            continue;
                        };
                        let list = exception_list(&node);
                        let exception_table = has_word(&node, "EXCEPTION-TABLE");
                        let destination = has_word(&node, "DESTINATION");
                        let error_message_at = (self.missing_error_message
                            && !exception_table
                            && !destination
                            && !class_based
                            && !list.as_ref().is_some_and(|l| l.names.iter().any(|n| n == "ERROR_MESSAGE")))
                        .then(|| list.as_ref().map_or_else(|| token_span(&first), |l| token_span(&l.keyword)));
                        self.check_call(&first, callee, list, exception_table, destination, false, &mut out);
                        if let Some(span) = error_message_at {
                            out.push((
                                span,
                                "No error_message, OTHERS does not catch a message that the function module sends \
                                 without RAISING"
                                    .into(),
                            ));
                        }
                    }
                    K::CallMethodStmt => {
                        let Some(path) = node.children().find(|c| c.kind() == K::PathExpr) else {
                            continue;
                        };
                        let parts = significant(&path);
                        let Some(NodeOrToken::Token(name)) = parts.last() else { continue };
                        if name.kind() != K::Ident {
                            continue;
                        }
                        let callee = resolve(ft, &path, &parts, parts.len() - 1).map(method_callee);
                        let list = exception_list(&node);
                        let exception_table = has_word(&node, "EXCEPTION-TABLE");
                        self.check_call(name, callee, list, exception_table, false, only_literals(Some(&node)), &mut out);
                    }
                    K::PathExpr => {
                        let parts = significant(&node);
                        for (i, e) in parts.iter().enumerate() {
                            let NodeOrToken::Node(args) = e else { continue };
                            if args.kind() != K::ArgList || i == 0 {
                                continue;
                            }
                            let Some(NodeOrToken::Token(name)) = parts.get(i - 1) else { continue };
                            if name.kind() != K::Ident {
                                continue;
                            }
                            let callee = resolve(ft, &node, &parts, i - 1).map(method_callee);
                            let list = exception_list(args);
                            self.check_call(name, callee, list, false, false, only_literals(Some(args)), &mut out);
                        }
                    }
                    _ => {}
                }
            }
            out
        });
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(UnhandledClassicException);
