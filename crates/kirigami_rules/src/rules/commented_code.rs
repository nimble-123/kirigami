//! `commented_code`: comment blocks that hold ABAP statements.

use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, SourceText, Span};
use kirigami_parser::abap::ast::{SourceFile, Statement};
use kirigami_parser::abap::{self, SyntaxKind as K};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "commented_code",
    title: "Find commented code",
    group: Group::Styleguide,
    tags: &[Tag::Styleguide, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports a block of comment lines that ends with a period and parses as at \
                  least one ABAP statement. The fix deletes the block. ABAP Doc (`\"!`) is no \
                  comment here.",
    bad_example: "* WRITE 'hello world'.",
    good_example: "",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "allow_include_in_fugr",
        description: "Allow commented INCLUDE statements in function groups.",
    }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CommentedCode {
    pub allow_include_in_fugr: bool,
}

impl Default for CommentedCode {
    fn default() -> CommentedCode {
        CommentedCode {
            allow_include_in_fugr: true,
        }
    }
}

fn is_comment_line(line: &str) -> bool {
    let t = line.trim();
    line.starts_with('*') || (t.starts_with('"') && !t[1..].starts_with('!'))
}

/// A statement as abaplint's statement parser sees it in the comment text.
struct Entry {
    /// Parsed as a statement (not unknown, not empty).
    known: bool,
    unknown: bool,
    include: bool,
    first_row: u32,
    last_row: u32,
    /// The last token is `.` or `,`.
    ends_punct: bool,
}

const NO_SPLIT: &[&str] = &[
    "CALL METHOD ",
    "RAISE EXCEPTION TYPE ",
    "READ TABLE ",
    "LOOP AT ",
    "SELECT SINGLE ",
    "CALL FUNCTION ",
];

/// Parses one statement's text; its kind if it is a statement without
/// errors.
fn categorize(text: &str) -> Option<K> {
    let src = SourceText::from_normalized(text);
    let parse = abap::parse(&src);
    let mut stmts = parse.source_file().statements();
    let first = stmts.next()?;
    if stmts.next().is_some() || is_unknown(&first) || first.kind() == K::EmptyStmt {
        return None;
    }
    Some(first.kind())
}

fn entries(code: &str) -> Vec<Entry> {
    let src = SourceText::from_normalized(code);
    let parse = abap::parse(&src);
    let lines = abap_syntax::LineIndex::new(src.text());
    let row = |o: u32| lines.line_of(o) as u32 + 1;
    let mut out = Vec::new();
    for stmt in parse.source_file().statements() {
        let mut tokens = stmt.tokens();
        tokens.extend(stmt.period());
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
            continue;
        };
        let start = u32::from(first.text_range().start());
        let end = u32::from(last.text_range().end());
        let unknown = is_unknown(&stmt);
        let mut entry = |known: bool, unknown: bool, include: bool, s: u32, e: u32, punct: bool| {
            out.push(Entry {
                known,
                unknown,
                include,
                first_row: row(s),
                last_row: row(e.saturating_sub(1).max(s)),
                ends_punct: punct,
            });
        };
        let ends_punct = matches!(last.text(), "." | ",");
        if unknown {
            let upper = crate::util::join_tokens(&tokens).to_ascii_uppercase();
            let mut split = None;
            if ends_punct && !NO_SPLIT.iter().any(|p| upper.starts_with(p)) {
                for i in 1..tokens.len() {
                    let r = row(u32::from(tokens[i].text_range().start()));
                    if r == row(u32::from(tokens[i - 1].text_range().start())) {
                        continue;
                    }
                    if tokens.len() - i == 1 {
                        continue;
                    }
                    let at = u32::from(tokens[i].text_range().start());
                    if let Some(kind) = categorize(Span::new(at, end).text(src.text())) {
                        split = Some((i, at, kind));
                        break;
                    }
                }
            }
            if let Some((i, at, kind)) = split {
                let before_end = u32::from(tokens[i - 1].text_range().end());
                let punct = matches!(tokens[i - 1].text(), "." | ",");
                entry(false, true, false, start, before_end, punct);
                entry(true, false, kind == K::IncludeStmt, at, end, ends_punct);
                continue;
            }
        }
        let known = !unknown && stmt.kind() != K::EmptyStmt;
        entry(known, unknown, stmt.kind() == K::IncludeStmt, start, end, ends_punct);
    }
    out
}

impl CommentedCode {
    fn is_code(&self, code: &str, fugr: bool) -> bool {
        if !code.ends_with('.') {
            return false;
        }
        let list = entries(code);
        for (i, e) in list.iter().enumerate() {
            if !e.known || (self.allow_include_in_fugr && fugr && e.include) {
                continue;
            }
            // a statement inside prose: unknown text before it, not closed
            // by a period or comma, and more unknown text after it on its
            // last line
            let split = i > 0
                && list[i - 1].unknown
                && !list[i - 1].ends_punct
                && list
                    .get(i + 1)
                    .is_some_and(|n| n.unknown && n.first_row == e.last_row);
            if split {
                continue;
            }
            return true;
        }
        false
    }
}

fn is_unknown(stmt: &Statement) -> bool {
    // a bare word (`e.` from `i.e.`) is no method call for abaplint
    let bare_call =
        stmt.kind() == K::CallStmt && stmt.tokens().iter().all(|t| t.kind() != K::LParen);
    // the last statement without a period
    let open = stmt.period().is_none() && stmt.chain().is_none();
    stmt.has_error() || stmt.kind() == K::MacroCallStmt || bare_call || open
}

impl Rule for CommentedCode {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, _file: &SourceFile, cx: &mut Context<'_>) {
        let fugr = cx.file.name.is_some_and(|n| n.object_type == "FUGR");
        let lines = cx.file.lines;
        let mut code = String::new();
        let mut range: Option<(u32, u32)> = None;
        let mut out = Vec::new();
        for i in 0..lines.line_count() {
            let line = lines.line_text(i);
            if is_comment_line(line) {
                let r = lines.line_range(i);
                let start = range.map_or(r.start as u32, |x| x.0);
                range = Some((start, r.end as u32));
                code.push_str(&line.trim()[1..]);
                code.push('\n');
            } else if let Some(r) = range.take() {
                if self.is_code(code.trim(), fugr) {
                    out.push(r);
                }
                code.clear();
            }
        }
        if let Some(r) = range
            && self.is_code(code.trim(), fugr)
        {
            out.push(r);
        }
        for (start, end) in out {
            let span = Span::new(start, end);
            let fix = Fix::safe("Delete commented code", vec![TextEdit::delete(span)]);
            cx.report_with_fix(span, "Commented code", fix);
        }
    }
}

declare_rule!(CommentedCode);
