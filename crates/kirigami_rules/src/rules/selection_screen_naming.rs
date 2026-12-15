//! `selection_screen_naming`: patterns for parameters, select-options and
//! selection screen elements.

use crate::naming::{self, Pattern, PatternKind, Patterns};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "selection_screen_naming",
    title: "Selection screen naming conventions",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Allows you to enforce a pattern, such as a prefix, for selection-screen variable names. \
                  Screen elements are the names of titles, comments, push buttons and tabs, and of \
                  tabbed blocks; an empty pattern turns the check off for that kind.",
    bad_example: "PARAMETERS carrid TYPE s_carr_id.",
    good_example: "PARAMETERS p_carrid TYPE s_carr_id.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "pattern_kind", description: "`required` (default) or `forbidden`." },
        OptionDoc { name: "ignore_names", description: "Names to ignore, in upper case." },
        OptionDoc { name: "ignore_patterns", description: "Patterns of names to ignore." },
        OptionDoc { name: "parameter", description: "The pattern for parameters (default `^P_.+$`)." },
        OptionDoc { name: "select_option", description: "The pattern for select-options (default `^S_.+$`)." },
        OptionDoc { name: "screen_element", description: "The pattern for screen elements (default `^SC_.+$`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectionScreenNaming {
    #[serde(alias = "patternKind")]
    pub pattern_kind: PatternKind,
    #[serde(alias = "ignoreNames")]
    pub ignore_names: Vec<String>,
    #[serde(alias = "ignorePatterns")]
    pub ignore_patterns: Vec<String>,
    pub parameter: String,
    #[serde(alias = "selectOption")]
    pub select_option: String,
    #[serde(alias = "screenElement")]
    pub screen_element: String,
    #[serde(skip)]
    compiled: [Pattern; 3],
    #[serde(skip)]
    ignored: Patterns,
}

impl Default for SelectionScreenNaming {
    fn default() -> SelectionScreenNaming {
        SelectionScreenNaming {
            pattern_kind: PatternKind::Required,
            ignore_names: Vec::new(),
            ignore_patterns: Vec::new(),
            parameter: "^P_.+$".into(),
            select_option: "^S_.+$".into(),
            screen_element: "^SC_.+$".into(),
            compiled: Default::default(),
            ignored: Patterns::default(),
        }
    }
}

/// The name of a selection screen element, like abaplint's first
/// `InlineField`: the name after `TITLE`, or after the position of
/// `COMMENT`, `PUSHBUTTON` and `TAB`, unless it is a text symbol; else the
/// block of `BEGIN OF TABBED BLOCK`.
fn screen_element(stmt: &Statement) -> Option<SyntaxToken> {
    let tokens: Vec<SyntaxToken> = stmt.tokens().into_iter().skip(1).collect();
    let word = |i: usize| tokens.get(i).map(|t| t.text().to_ascii_uppercase());
    let is_text = |t: &SyntaxToken| t.text().get(..5).is_some_and(|p| p.eq_ignore_ascii_case("TEXT-"));
    let name = |t: Option<&SyntaxToken>| t.filter(|t| t.kind() == K::Word && !is_text(t)).cloned();
    match word(0).as_deref() {
        Some("COMMENT" | "PUSHBUTTON" | "TAB") => {
            let close = tokens.iter().position(|t| t.kind() == K::RParen)?;
            name(tokens.get(close + 1))
        }
        Some("INCLUDE") => None,
        Some("BEGIN") if word(2).as_deref() == Some("TABBED") => name(tokens.get(4)),
        Some("BEGIN") => {
            let title = (0..tokens.len()).find(|&i| word(i).as_deref() == Some("TITLE"))?;
            name(tokens.get(title + 1))
        }
        _ => None,
    }
}

impl Rule for SelectionScreenNaming {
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
        let ignored = self.ignored.get(&self.ignore_patterns);
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            let (i, source, token) = match stmt.syntax().kind() {
                K::ParametersStmt => (0, &self.parameter, stmt.tokens().into_iter().nth(1)),
                K::SelectOptionsStmt => (1, &self.select_option, stmt.tokens().into_iter().nth(1)),
                K::SelectionScreenStmt => (2, &self.screen_element, screen_element(&stmt)),
                _ => continue,
            };
            let Some(token) = token else { continue };
            if source.is_empty() {
                continue;
            }
            // abaplint checks the first token: `sc_x` of `sc_x-y`
            let text = token.text();
            let name = &text[..text.find('-').unwrap_or(text.len())];
            if naming::violates(name, self.compiled[i].get(source), self.pattern_kind, &self.ignore_names, ignored) {
                let start = u32::from(token.text_range().start());
                let message = match self.pattern_kind {
                    PatternKind::Required => format!("Selection-Screen variable name does not match pattern {source}: {name}"),
                    PatternKind::Forbidden => format!("Selection-Screen variable name must not match pattern {source}: {name}"),
                };
                cx.report(Span::new(start, start + name.len() as u32), message);
            }
        }
    }
}

declare_rule!(SelectionScreenNaming);
