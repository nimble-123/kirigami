//! `obsolete_statement`: statements and additions that ABAP keeps only for
//! compatibility.

use crate::util::{
    concat_upper, delete_statement, element_text, first_token, node_span, operands,
    statement_span, token_span,
};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, Version, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

macro_rules! options {
    ($($name:ident $(as $key:literal)?: $doc:literal,)*) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct ObsoleteStatement {
            $(#[doc = $doc] $(#[serde(rename = $key)])? pub $name: bool,)*
        }

        impl Default for ObsoleteStatement {
            fn default() -> ObsoleteStatement {
                ObsoleteStatement { $($name: true,)* }
            }
        }

        const OPTIONS: &[OptionDoc] = &[
            $(OptionDoc { name: option_name!($name $(, $key)?), description: $doc },)*
        ];
    };
}

macro_rules! option_name {
    ($name:ident) => {
        stringify!($name)
    };
    ($name:ident, $key:literal) => {
        $key
    };
}

options! {
    refresh: "REFRESH",
    compute: "COMPUTE",
    add: "ADD",
    subtract: "SUBTRACT",
    multiply: "MULTIPLY",
    divide: "DIVIDE",
    move_ as "move": "MOVE",
    requested: "IS REQUESTED",
    occurs: "OCCURS",
    set_extended: "SET EXTENDED CHECK",
    with_header_line: "WITH HEADER LINE",
    field_symbol_structure: "FIELD-SYMBOLS … STRUCTURE",
    type_pools: "TYPE-POOLS",
    load: "The addition LOAD of CLASS and INTERFACE",
    parameter: "PARAMETER instead of PARAMETERS",
    ranges: "RANGES",
    communication: "COMMUNICATION",
    pack: "PACK",
    select_without_into: "SELECT without INTO",
    free_memory: "FREE MEMORY without ID",
    exit_from_sql: "EXIT FROM SQL",
    sort_by_fs: "SORT itab BY <fs>",
    call_transformation: "CALL TRANSFORMATION … OBJECTS",
    regex: "POSIX regular expressions (FIND/REPLACE REGEX, posix methods of cl_abap_regex and cl_abap_matcher, regex = of built-in functions), from v756",
    occurences: "OCCURENCES instead of OCCURRENCES",
    client_specified: "CLIENT SPECIFIED, from v754",
    form_definition: "FORM … DEFINITION",
    form_implementation: "FORM … IMPLEMENTATION",
    common_part: "COMMON PART",
    field_groups: "FIELD-GROUPS",
    replace_into: "REPLACE … INTO",
    loop_extract: "LOOP over an extract",
    sort_extract: "SORT of an extract",
    translate: "TRANSLATE",
    get_reference: "GET REFERENCE, with ABAP Cloud only",
}

static META: Meta = Meta {
    id: "obsolete_statement",
    title: "Obsolete statements",
    group: Group::Styleguide,
    tags: &[Tag::SingleFile, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Reports obsolete statements and additions; each check has an option. Fixes \
                  rewrite them where the replacement is clear, not in chained statements.",
    bad_example: "REFRESH itab.",
    good_example: "CLEAR itab.",
    pragma: None,
    pseudo_comment: None,
    options: OPTIONS,
};

/// Built-in string functions that take a POSIX regular expression with
/// `regex =`.
const REGEX_FUNCTIONS: &[&str] = &[
    "contains",
    "count",
    "find",
    "find_end",
    "match",
    "matches",
    "replace",
    "substring_after",
    "substring_before",
    "substring_from",
    "substring_to",
];

fn is_word(t: &SyntaxToken, word: &str) -> bool {
    t.text().eq_ignore_ascii_case(word)
}

/// The direct token of the statement node with this text.
fn direct_word(node: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| is_word(t, word))
}

/// A token with this text anywhere in the statement node.
fn any_word(node: &SyntaxNode, word: &str) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| is_word(t, word))
}

impl Rule for ObsoleteStatement {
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
        // the parts of a chained statement share their start; report once
        let mut prev: Option<u32> = None;
        for stmt in file.statements() {
            self.check(&stmt, &mut prev, cx);
        }
    }
}

impl ObsoleteStatement {
    fn check(&self, stmt: &Statement, prev: &mut Option<u32>, cx: &mut Context<'_>) {
        let kind = stmt.kind();
        let node = stmt.syntax();
        let span = statement_span(stmt);
        let text = cx.text();
        let first = first_token(stmt);
        let first_text = first.as_ref().map_or("", |t| t.text()).to_string();
        // most statements need no token list; build it on first use
        let tokens_cell = std::cell::OnceCell::new();
        let tokens = || tokens_cell.get_or_init(|| stmt.tokens());
        let version = cx.settings.version;

        let obsolete = match kind {
            K::RefreshStmt => self.refresh,
            K::ComputeStmt => self.compute,
            K::AddStmt => self.add,
            K::SubtractStmt => self.subtract,
            K::MultiplyStmt => self.multiply,
            K::DivideStmt => self.divide,
            K::ClassDeferredStmt | K::InterfaceDeferredStmt => {
                self.load && direct_word(node, "LOAD").is_some()
            }
            K::MoveStmt => {
                self.move_
                    && first_text.eq_ignore_ascii_case("MOVE")
                    && !tokens().get(1).is_some_and(|t| is_word(t, "EXACT"))
            }
            _ => false,
        };
        if obsolete {
            if *prev != Some(span.start) {
                let message = format!("Statement \"{first_text}\" is obsolete");
                match self.fix(stmt, text) {
                    Some(fix) => cx.report_with_fix(span, message, fix),
                    None => cx.report(span, message),
                }
            }
            *prev = Some(span.start);
        }

        let simple = |cx: &mut Context<'_>, on: bool, message: &str| {
            if on {
                cx.report(span, message);
            }
        };
        match kind {
            K::SetExtendedCheckStmt => simple(cx, self.set_extended, "SET EXTENDED CHECK is obsolete"),
            K::CommunicationStmt => simple(cx, self.communication, "COMMUNICATION is obsolete"),
            K::DataStmt
                if self.common_part
                    && node
                        .children()
                        .filter_map(kirigami_parser::abap::ast::Declaration::cast)
                        .any(|d| d.is_begin() && direct_word(d.syntax(), "COMMON").is_some()) =>
            {
                cx.report(span, "COMMON PART is obsolete");
            }
            K::ReplaceStmt if self.replace_into && direct_word(node, "INTO").is_some() => {
                cx.report(span, "REPLACE INTO is obsolete");
            }
            K::PackStmt => simple(cx, self.pack, "PACK is obsolete"),
            K::FieldGroupsStmt => simple(cx, self.field_groups, "FIELD-GROUPS is obsolete"),
            K::ParametersStmt if self.parameter && first_text.eq_ignore_ascii_case("PARAMETER") => {
                let fix = first.as_ref().map(|t| {
                    Fix::safe(
                        "Replace PARAMETER with PARAMETERS",
                        vec![TextEdit::replace(token_span(t), "PARAMETERS")],
                    )
                });
                let message = "Use PARAMETERS instead of PARAMETER";
                match fix {
                    Some(fix) => cx.report_with_fix(span, message, fix),
                    None => cx.report(span, message),
                }
            }
            K::RangesStmt if self.ranges => {
                let ops = operands(stmt);
                let keywords = node
                    .children_with_tokens()
                    .filter(|e| e.kind() == K::Keyword)
                    .count();
                let fix = (stmt.chain().is_none() && ops.len() == 2 && keywords == 2)
                .then(|| {
                    let replacement = format!(
                        "TYPES {} LIKE RANGE OF {}.",
                        element_text(text, &ops[0]),
                        element_text(text, &ops[1])
                    );
                    Fix::safe(
                        "Replace with TYPES … LIKE RANGE OF",
                        vec![TextEdit::replace(with_period(stmt, span), replacement)],
                    )
                });
                let message = "Use LIKE RANGE OF instead of RANGES";
                match fix {
                    Some(fix) => cx.report_with_fix(span, message, fix),
                    None => cx.report(span, message),
                }
            }
            K::FormDefinitionStmt => simple(cx, self.form_definition, "FORM DEFINITION"),
            K::FormStmt
                if self.form_implementation && direct_word(node, "IMPLEMENTATION").is_some() =>
            {
                cx.report(span, "FORM IMPLEMENTATION");
            }
            _ => {}
        }

        if self.select_without_into
            && kind == K::SelectStmt
            && !node.descendants().any(|n| n.kind() == K::SqlInto)
        {
            let fields = node
                .descendants()
                .find(|n| n.kind() == K::SqlFieldList)
                .map(|n| {
                    n.descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !t.kind().is_trivia())
                        .map(|t| t.text().to_ascii_uppercase())
                        .collect::<String>()
                })
                .unwrap_or_default();
            if fields != "COUNT(*)" {
                cx.report(span, "SELECT without INTO");
            }
        }

        if self.requested && kind == K::IfStmt {
            for cmp in node.descendants().filter(|n| n.kind() == K::ComparisonExpr) {
                if let Some(t) = direct_word(&cmp, "REQUESTED") {
                    let fix = Fix::safe(
                        "Replace IS REQUESTED with IS SUPPLIED",
                        vec![TextEdit::replace(token_span(&t), "SUPPLIED")],
                    );
                    cx.report_with_fix(token_span(&t), "IS REQUESTED is obsolete", fix);
                }
            }
        }

        if self.occurs {
            let occurs = match kind {
                K::DescribeStmt | K::RangesStmt => direct_word(node, "OCCURS"),
                _ => node
                    .children()
                    .filter(|n| n.kind() == K::Declaration)
                    .find_map(|d| direct_word(&d, "OCCURS"))
                    // not a component named `occurs`
                    .filter(|t| t.kind() == K::Keyword),
            };
            if let Some(t) = occurs {
                cx.report(token_span(&t), "OCCURS is obsolete");
            }
        }

        if self.with_header_line
            && kind == K::DataStmt
            && concat_upper(stmt).contains("WITH HEADER LINE")
            && let Some(t) = tokens().iter().find(|t| is_word(t, "WITH"))
        {
            cx.report(token_span(t), "WITH HEADER LINE is obsolete");
        }

        if self.field_symbol_structure
            && kind == K::FieldSymbolStmt
            && let Some(t) = direct_word(node, "STRUCTURE")
        {
            cx.report(token_span(&t), "FIELD-SYMBOLS ... STRUCTURE is obsolete");
        }

        if self.type_pools && kind == K::TypePoolsStmt {
            let fix = (stmt.chain().is_none()).then(|| {
                Fix::safe(
                    "Delete TYPE-POOLS",
                    vec![delete_statement(text, with_period(stmt, span))],
                )
            });
            let message = "Statement \"TYPE-POOLS\" is obsolete";
            match fix {
                Some(fix) => cx.report_with_fix(span, message, fix),
                None => cx.report(span, message),
            }
        }

        if self.free_memory && kind == K::FreeMemoryStmt && concat_upper(stmt) == "FREE MEMORY" {
            cx.report(span, "Statement \"FREE MEMORY\" without ID is obsolete");
        }

        if self.exit_from_sql && kind == K::ExitStmt && concat_upper(stmt) == "EXIT FROM SQL" {
            cx.report(span, "Statement \"EXIT FROM SQL\" is obsolete");
        }

        if self.sort_by_fs && kind == K::SortStmt {
            let after_by = tokens()
                .iter()
                .position(|t| is_word(t, "BY"))
                .and_then(|i| tokens().get(i + 1));
            let next_is_field_symbol = after_by.is_some_and(|t| {
                t.text().starts_with('<')
                    && t.text().ends_with('>')
                    && tokens().len() == tokens().iter().position(|x| x == t).unwrap_or(0) + 1
            });
            if next_is_field_symbol {
                cx.report(span, "Statement \"SORT itab BY <fs>\" is obsolete");
            }
        }

        if self.call_transformation
            && kind == K::CallTransformationStmt
            && any_word(node, "OBJECTS").is_some()
        {
            cx.report(span, "Use PARAMETERS instead of OBJECTS");
        }

        if self.occurences
            && kind == K::ReplaceStmt
            && tokens().iter().any(|t| is_word(t, "OCCURENCES"))
        {
            cx.report(span, "Use \"OCCURRENCES\"");
        }

        if self.loop_extract && kind == K::LoopStmt && tokens().len() == 1 {
            cx.report(span, "LOOP extract");
        }

        if self.sort_extract && kind == K::SortStmt && tokens().len() == 1 {
            cx.report(span, "SORT extract");
        }

        if self.translate && kind == K::TranslateStmt {
            let fix = self.translate_fix(stmt, span, text);
            match fix {
                Some(fix) => cx.report_with_fix(span, "TRANSLATE is obsolete", fix),
                None => cx.report(span, "TRANSLATE is obsolete"),
            }
        }

        if self.get_reference && kind == K::GetReferenceStmt && cx.settings.cloud {
            cx.report(span, "GET REFERENCE is deprecated, use REF");
        }

        if version >= Version::V754
            && self.client_specified
            && matches!(
                kind,
                K::SelectStmt
                    | K::DeleteDatabaseStmt
                    | K::InsertDatabaseStmt
                    | K::ModifyDatabaseStmt
                    | K::UpdateDatabaseStmt
            )
            && concat_upper(stmt).contains(" CLIENT SPECIFIED")
        {
            cx.report(span, "Use USING CLIENT");
        }

        if version >= Version::V756 && self.regex {
            if matches!(kind, K::FindStmt | K::ReplaceStmt) {
                if direct_word(node, "REGEX").is_some() {
                    cx.report(span, "REGEX obsolete, use PCRE");
                }
            } else if contains_ignore_case(span.text(text), b"regex")
                || contains_ignore_case(span.text(text), b"posix")
            {
                // cheap filter first: most statements have no regex at all
                self.check_regex_calls(stmt, span, cx);
            }
        }
    }

    /// `cl_abap_regex=>create_posix`, posix methods of `cl_abap_matcher` and
    /// `regex =` of built-in functions.
    fn check_regex_calls(&self, stmt: &Statement, span: Span, cx: &mut Context<'_>) {
        let node = stmt.syntax();
        let first_call = node
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == K::Selector && t.text() == "=>");
        if let Some(sel) = first_call {
            let class = sel.prev_token().filter(|t| t.kind() == K::Ident);
            let method = sel.next_token().filter(|t| t.kind() == K::Ident);
            if let (Some(class), Some(method)) = (class, method) {
                let class = class.text().to_ascii_lowercase();
                let method = method.text().to_ascii_lowercase();
                if class == "cl_abap_regex" && method == "create_posix" {
                    cx.report(span, "create_posix obsolete, use create_pcre");
                } else if class == "cl_abap_matcher" && method.contains("posix") {
                    cx.report(span, "posix methods obsolete, use pcre methods");
                }
            }
        }
        let posix_pragma = stmt.pragmas().iter().any(|p| {
            abap_syntax::pragma::Pragma::parse(p.text()).is_some_and(|p| p.is("REGEX_POSIX"))
        });
        if posix_pragma {
            return;
        }
        for path in node.descendants().filter(|n| n.kind() == K::PathExpr) {
            let mut children = path
                .children_with_tokens()
                .filter(|e| !e.kind().is_trivia());
            let Some(name) = children.next().and_then(|e| e.into_token()) else {
                continue;
            };
            let Some(args) = children.next().and_then(|e| e.into_node()) else {
                continue;
            };
            let function = name.text().to_ascii_lowercase();
            if name.kind() != K::Ident
                || args.kind() != K::ArgList
                || !REGEX_FUNCTIONS.contains(&function.as_str())
            {
                continue;
            }
            for arg in args.children().filter(|n| n.kind() == K::NamedArg) {
                let first = arg
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !t.kind().is_trivia());
                if let Some(first) = first.filter(|t| is_word(t, "regex")) {
                    cx.report(
                        token_span(&first),
                        format!("regex = of {function}( ) is POSIX, obsolete, use pcre ="),
                    );
                }
            }
        }
    }

    /// The fix for the statements reported as "is obsolete".
    fn fix(&self, stmt: &Statement, text: &str) -> Option<Fix> {
        if stmt.chain().is_some() {
            return None;
        }
        let span = statement_span(stmt);
        let whole = with_period(stmt, span);
        let tokens = stmt.tokens();
        let ops = operands(stmt);
        let op = |i: usize| ops.get(i).map(|e| element_text(text, e));
        let replace = |title: &str, replacement: String| {
            Some(Fix::safe(title, vec![TextEdit::replace(whole, replacement)]))
        };
        match stmt.kind() {
            K::RefreshStmt => {
                if tokens.iter().any(|t| is_word(t, "FROM")) {
                    return None;
                }
                let first = tokens.first()?;
                Some(Fix::safe(
                    "Replace REFRESH with CLEAR",
                    vec![TextEdit::replace(token_span(first), "CLEAR")],
                ))
            }
            K::ComputeStmt => {
                let first = tokens.first()?;
                if tokens.get(1).is_some_and(|t| is_word(t, "EXACT")) {
                    let (target, source) = (op(0)?, op(1)?);
                    replace(
                        "Replace with EXACT",
                        format!("{target} = EXACT #( {source} )."),
                    )
                } else {
                    let next = tokens.get(1)?;
                    let start = token_span(first).start;
                    let end = token_span(next).start;
                    Some(Fix::safe(
                        "Remove COMPUTE",
                        vec![TextEdit::delete(Span::new(start, end))],
                    ))
                }
            }
            K::AddStmt | K::SubtractStmt if ops.len() == 2 => {
                let (source, target) = (op(0)?, op(1)?);
                let sign = if stmt.kind() == K::AddStmt { '+' } else { '-' };
                replace(
                    "Replace with an assignment",
                    format!("{target} = {target} {sign} {source}."),
                )
            }
            K::MultiplyStmt | K::DivideStmt if ops.len() == 2 => {
                let (target, source) = (op(0)?, op(1)?);
                let sign = if stmt.kind() == K::MultiplyStmt { '*' } else { '/' };
                replace(
                    "Replace with an assignment",
                    format!("{target} = {target} {sign} {source}."),
                )
            }
            K::MoveStmt if ops.len() == 2 || ops.len() == 3 => {
                // MOVE a TO b, or MOVE a ?TO b (`?TO` is no keyword)
                let (source, target, operator) = if ops.len() == 3 {
                    if !op(1)?.eq_ignore_ascii_case("?TO") {
                        return None;
                    }
                    (op(0)?, op(2)?, "?=")
                } else {
                    (op(0)?, op(1)?, "=")
                };
                replace(
                    "Replace with an assignment",
                    format!("{target} {operator} {source}."),
                )
            }
            K::ClassDeferredStmt | K::InterfaceDeferredStmt => {
                let load = tokens.iter().find(|t| is_word(t, "LOAD"))?;
                let prev = tokens.iter().take_while(|t| *t != load).last()?;
                Some(Fix::safe(
                    "Remove LOAD",
                    vec![TextEdit::delete(Span::new(
                        token_span(prev).end,
                        token_span(load).end,
                    ))],
                ))
            }
            _ => None,
        }
    }

    /// `TRANSLATE target TO UPPER|LOWER CASE.` → `target = to_upper( target ).`
    fn translate_fix(&self, stmt: &Statement, span: Span, text: &str) -> Option<Fix> {
        if stmt.chain().is_some() {
            return None;
        }
        let tokens = stmt.tokens();
        let upper = tokens.iter().any(|t| is_word(t, "UPPER"));
        let lower = tokens.iter().any(|t| is_word(t, "LOWER"));
        if !upper && !lower {
            return None;
        }
        let target = stmt
            .syntax()
            .children()
            .find(|n| n.kind() == K::PathExpr)
            .map(|n| node_span(&n).text(text).to_string())?;
        let function = if upper { "to_upper" } else { "to_lower" };
        Some(Fix::safe(
            format!("Replace with {function}( )"),
            vec![TextEdit::replace(
                with_period(stmt, span),
                format!("{target} = {function}( {target} )."),
            )],
        ))
    }
}

/// The span of a statement including its period.
fn with_period(stmt: &Statement, span: Span) -> Span {
    match stmt.period() {
        Some(p) => Span::new(span.start, token_span(&p).end.max(span.end)),
        None => span,
    }
}

declare_rule!(ObsoleteStatement);

/// Whether `haystack` contains the lowercase ASCII `needle`, ignoring case.
fn contains_ignore_case(haystack: &str, needle: &[u8]) -> bool {
    let (b, n) = (haystack.as_bytes(), needle.len());
    let (lower, upper) = (needle[0].to_ascii_lowercase(), needle[0].to_ascii_uppercase());
    b.len() >= n
        && (0..=b.len() - n)
            .any(|i| (b[i] == lower || b[i] == upper) && b[i..i + n].eq_ignore_ascii_case(needle))
}
