//! `keyword_case`: keywords in one case, identifiers in lower case.

use crate::util::{global_class, is_exception_class, token_span};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "keyword_case",
    title: "Keyword case",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::SingleFile, Tag::Quickfix, Tag::Layout],
    severity: Severity::Warning,
    description: "Reports statements with keywords not in the configured case (`style`, upper \
                  by default) or identifiers not in lower case; one finding per statement, the \
                  first `max_issues_per_file` statements of a file. The fix changes the case.",
    bad_example: "write 'hello world'.",
    good_example: "WRITE 'hello world'.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "style", description: "`upper` (default) or `lower`." },
        OptionDoc { name: "ignore_exceptions", description: "Skip global exception classes (default on)." },
        OptionDoc {
            name: "ignore_lower_class_implmentation_statement",
            description: "Do not check the class name in `CLASS … IMPLEMENTATION` (default on; spelled as in abaplint).",
        },
        OptionDoc { name: "ignore_global_class_definition", description: "Skip the definition of a global class." },
        OptionDoc { name: "ignore_global_interface", description: "Skip a global interface." },
        OptionDoc { name: "ignore_function_module_name", description: "Do not check the name in `FUNCTION`." },
        OptionDoc {
            name: "ignore_global_class_boundaries",
            description: "Skip only the CLASS/ENDCLASS and INTERFACE/ENDINTERFACE statements of a global class or interface.",
        },
        OptionDoc { name: "ignore_keywords", description: "Keywords not to check." },
        OptionDoc { name: "max_issues_per_file", description: "The most findings per file; 10 if not set or below 1." },
    ],
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Upper,
    Lower,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeywordCase {
    pub style: Style,
    pub ignore_exceptions: bool,
    pub ignore_lower_class_implmentation_statement: bool,
    pub ignore_global_class_definition: bool,
    pub ignore_global_interface: bool,
    pub ignore_function_module_name: bool,
    pub ignore_global_class_boundaries: bool,
    pub ignore_keywords: Vec<String>,
    pub max_issues_per_file: Option<i64>,
}

impl Default for KeywordCase {
    fn default() -> KeywordCase {
        KeywordCase {
            style: Style::Upper,
            ignore_exceptions: true,
            ignore_lower_class_implmentation_statement: true,
            ignore_global_class_definition: false,
            ignore_global_interface: false,
            ignore_function_module_name: false,
            ignore_global_class_boundaries: false,
            ignore_keywords: Vec::new(),
            max_issues_per_file: Some(10),
        }
    }
}

/// Which statements to skip, with the state the global class and
/// interface options need.
#[derive(Default)]
struct Skip {
    skip: bool,
    global_class: bool,
    global_interface: bool,
}

fn is_global(stmt: &Statement) -> bool {
    stmt.tokens().iter().any(|t| t.kind() == K::Keyword && t.text().eq_ignore_ascii_case("PUBLIC"))
}

impl Skip {
    fn statement(&mut self, conf: &KeywordCase, stmt: &Statement) -> bool {
        let kind = stmt.kind();
        if matches!(kind, K::UnknownStmt | K::MacroCallStmt)
            || stmt.syntax().descendants().any(|n| n.kind() == K::Error)
            || stmt.syntax().ancestors().any(|a| a.kind() == K::ExecSqlBlock)
        {
            return true;
        }
        if conf.ignore_global_class_boundaries {
            if kind == K::InterfaceStmt && is_global(stmt) {
                self.global_interface = true;
                return true;
            } else if self.global_interface && kind == K::EndInterfaceStmt {
                return true;
            }
            if kind == K::ClassDefinitionStmt && is_global(stmt) {
                self.global_class = true;
                return true;
            } else if self.global_class && matches!(kind, K::EndClassStmt | K::ClassImplementationStmt) {
                return true;
            }
        }
        if conf.ignore_global_class_definition {
            if kind == K::ClassDefinitionStmt && is_global(stmt) {
                self.skip = true;
                return true;
            } else if self.skip && kind == K::EndClassStmt {
                self.skip = false;
                return true;
            } else if self.skip {
                return true;
            }
        }
        if conf.ignore_global_interface {
            if kind == K::InterfaceStmt && is_global(stmt) {
                self.skip = true;
                return true;
            } else if self.skip && kind == K::EndInterfaceStmt {
                self.skip = false;
                return true;
            } else if self.skip {
                return true;
            }
        }
        false
    }
}

/// Words in string template formatting options (`DATE = ISO`) that
/// abaplint reads as keywords.
const FORMAT_OPTIONS: &[&str] = &[
    "ALPHA", "CASE", "SIGN", "STYLE", "NUMBER", "DATE", "TIME", "TIMESTAMP", "ALIGN", "XSD",
];

/// SQL functions that abaplint reads as keywords.
const SQL_FUNCTIONS: &[&str] = &["COUNT", "MIN", "MAX", "SUM", "AVG"];

/// Whether the token is followed directly by the `(` of an argument list.
pub(crate) fn opens_call(t: &SyntaxToken) -> bool {
    t.next_token()
        .is_some_and(|n| n.kind() == K::LParen && n.parent().is_some_and(|p| p.kind() == K::ArgList))
}

/// Whether the token is the whole type of a `TYPE`, like `TYPE table`.
pub(crate) fn alone_in_type(t: &SyntaxToken) -> bool {
    t.parent().is_some_and(|p| {
        p.kind() == K::TypeSpec
            && p.children_with_tokens().filter(|e| !e.kind().is_trivia()).count() == 1
    })
}

/// Identifiers in kirigami's tree that abaplint's grammar knows as
/// keywords.
pub(crate) fn is_keyword_like(t: &SyntaxToken, tokens: &[SyntaxToken], i: usize) -> bool {
    let upper = t.text().to_ascii_uppercase();
    let previous = |n: usize| i.checked_sub(n).and_then(|j| tokens.get(j)).map(|p| p.text().to_ascii_uppercase());
    let in_node = |kind: K| t.parent_ancestors().any(|a| a.kind() == kind);
    // DATE = ISO in a string template
    if in_node(K::TemplateEmbed)
        && previous(1).as_deref() == Some("=")
        && previous(2).is_some_and(|o| FORMAT_OPTIONS.contains(&o.as_str()))
    {
        return true;
    }
    // text-001: a text symbol
    if upper == "TEXT"
        && tokens.get(i + 1).is_some_and(|n| n.text() == "-")
        && tokens.get(i + 2).is_some_and(|n| n.text().len() == 3 && n.text().bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return true;
    }
    // WRITE … COLOR col_negative
    if upper.starts_with("COL_") && previous(1).as_deref() == Some("COLOR") {
        return true;
    }
    // COUNT(*), MIN( … ) in SQL
    SQL_FUNCTIONS.contains(&upper.as_str())
        && tokens.get(i + 1).is_some_and(|n| n.text().starts_with('('))
        && t.parent_ancestors().any(|a| format!("{:?}", a.kind()).starts_with("Sql"))
}

/// The part of an identifier that abaplint checks: in an entity path like
/// `/dmo/i_travel_u\\_booking` only the entity, not the association.
fn name_part(text: &str) -> &str {
    text.split('\\').next().unwrap_or(text)
}

/// Whether an unparsed word is a text symbol like `text-001`.
fn is_text_symbol_word(text: &str) -> bool {
    text.len() == 8
        && text[..5].eq_ignore_ascii_case("text-")
        && text.bytes().skip(5).all(|b| b.is_ascii_alphanumeric())
}

/// Whether the token follows an association in an entity path, like the
/// action in `/dmo/r_travel_d\\booking~validatePrice`; abaplint checks only
/// the entity.
fn after_association(t: &SyntaxToken) -> bool {
    let mut prev = t.prev_token();
    while let Some(p) = prev {
        if p.parent() != t.parent() {
            return false;
        }
        if p.kind() == K::Ident && p.text().contains('\\') {
            return true;
        }
        prev = p.prev_token();
    }
    false
}

/// The span and text of a violating token that the finding covers.
fn checked(t: &SyntaxToken, keyword: bool) -> (Span, &str) {
    let span = token_span(t);
    if keyword && t.kind() == K::Word {
        return (Span::new(span.start, span.start + 4), &t.text()[..4]);
    }
    if keyword {
        return (span, t.text());
    }
    let name = name_part(t.text());
    (Span::new(span.start, span.start + name.len() as u32), name)
}

impl KeywordCase {
    /// The first part of a keyword with dashes (`CLASS-methods`) in the
    /// wrong case, with its offset; the whole text if none is.
    fn wrong_part<'a>(&self, text: &'a str) -> (u32, &'a str) {
        let mut offset = 0;
        for part in text.split('-') {
            let wrong = if self.style == Style::Upper {
                part != part.to_uppercase()
            } else {
                part != part.to_lowercase()
            };
            if wrong {
                return (offset, part);
            }
            offset += part.len() as u32 + 1;
        }
        (0, text)
    }

    /// The edits that change the case of all violating tokens.
    fn edits(&self, found: &[(SyntaxToken, bool)]) -> Vec<TextEdit> {
        found
            .iter()
            .map(|(t, keyword)| {
                let (span, part) = checked(t, *keyword);
                let text = if *keyword && self.style == Style::Upper {
                    part.to_uppercase()
                } else {
                    part.to_lowercase()
                };
                TextEdit::replace(span, text)
            })
            .collect()
    }

    fn violates(&self, keyword: &str) -> bool {
        if self.ignore_keywords.iter().any(|k| k.eq_ignore_ascii_case(keyword)) {
            return false;
        }
        match self.style {
            Style::Lower => keyword != keyword.to_lowercase(),
            Style::Upper => keyword != keyword.to_uppercase(),
        }
    }

    /// The tokens of a statement that break the rule, and whether each is
    /// a keyword.
    fn violations(&self, stmt: &Statement) -> Vec<(SyntaxToken, bool)> {
        let kind = stmt.kind();
        let tokens = stmt.tokens();
        let mut out = Vec::new();
        for (i, t) in tokens.iter().enumerate() {
            let text = t.text();
            let keyword = match t.kind() {
                // `lines( … )` and other built-in functions are names to abaplint
                // … and so is the generic type in `TYPE table`
                K::Keyword => !opens_call(t) && !alone_in_type(t),
                K::Operator if text.chars().all(|c| c.is_ascii_alphabetic()) => true,
                K::Ident => is_keyword_like(t, &tokens, i),
                // `TITLE text-001` in the words of SELECTION-SCREEN
                K::Word if is_text_symbol_word(text) => {
                    if self.violates(&text[..4]) {
                        out.push((t.clone(), true));
                    }
                    continue;
                }
                _ => continue,
            };
            if keyword {
                if self.violates(text) {
                    out.push((t.clone(), true));
                }
                continue;
            }
            if self.ignore_lower_class_implmentation_statement && kind == K::ClassImplementationStmt {
                continue;
            }
            let upper = text.to_ascii_uppercase();
            if upper == "OTHERS" || (upper == "TEXT" && tokens.get(i + 1).is_some_and(|n| n.text() == "-")) {
                continue;
            }
            if self.ignore_function_module_name && kind == K::FunctionStmt && upper != "FUNCTION" {
                continue;
            }
            if upper == "SCREEN" && matches!(kind, K::ModifyInternalStmt | K::ModifyDatabaseStmt | K::ModifyScreenStmt | K::LoopAtScreenStmt | K::LoopStmt) {
                continue;
            }
            let name = name_part(text);
            if name != name.to_lowercase() && !after_association(t) {
                out.push((t.clone(), false));
            }
        }
        out
    }
}

impl Rule for KeywordCase {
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
        if self.ignore_exceptions && cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            match global_class(cx) {
                Some(def) if !is_exception_class(cx.registry, def) => {}
                _ => return,
            }
        }
        let max = self.max_issues_per_file.filter(|m| *m >= 1).unwrap_or(10) as usize;
        let mut skip = Skip::default();
        // The finding not yet reported: later parts of its chain, which
        // abaplint does not report on their own, add their edits to it, so
        // that one fix run changes the whole chain.
        let mut pending: Option<(u32, Span, String, Vec<TextEdit>)> = None;
        let mut count = 0;
        for stmt in file.statements() {
            if skip.statement(self, &stmt) {
                continue;
            }
            let found = self.violations(&stmt);
            let Some((first, keyword)) = found.first() else {
                continue;
            };
            let start = token_span(first).start;
            let edits = self.edits(&found);
            if let Some((key, _, _, pending_edits)) = pending.as_mut()
                && *key == start
            {
                for e in edits {
                    if !pending_edits.iter().any(|p| p.span == e.span) {
                        pending_edits.push(e);
                    }
                }
                continue;
            }
            if count >= max {
                break;
            }
            if let Some((_, span, message, edits)) = pending.take() {
                cx.report_with_fix(span, message, Fix::safe("Change the case", edits));
            }
            let in_chain = stmt.syntax().parent().is_some_and(|p| p.kind() == K::ChainStmt);
            let (last, last_keyword) = if in_chain { &found[0] } else { &found[found.len() - 1] };
            let (report_start, message) = if *keyword {
                let style = if self.style == Style::Upper { "upper" } else { "lower" };
                // abaplint's tokens end at a dash: it names the first part of
                // `class-methods` that is wrong
                let (offset, part) = self.wrong_part(checked(first, true).1);
                (start + offset, format!("Keyword should be {style} case: \"{part}\""))
            } else {
                (start, format!("Identifiers should be lower case: \"{}\"", checked(first, false).1))
            };
            let span = Span::new(report_start, checked(last, *last_keyword).0.end.max(report_start));
            pending = Some((start, span, message, edits));
            count += 1;
        }
        if let Some((_, span, message, edits)) = pending {
            cx.report_with_fix(span, message, Fix::safe("Change the case", edits));
        }
    }
}

declare_rule!(KeywordCase);
