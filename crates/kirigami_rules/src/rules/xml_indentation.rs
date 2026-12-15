//! `xml_indentation`: abapGit XML files are indented by one blank per
//! element level.

use crate::{Context, Fix, Group, Interests, Meta, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_semantic::Language;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "xml_indentation",
    title: "XML indentation",
    group: Group::Whitespace,
    tags: &[Tag::Whitespace, Tag::Quickfix, Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks that each line of an abapGit XML file is indented by one blank per level. \
                  abapGit compares the file it serializes with the one in the repository byte by byte, \
                  so other indentation shows as a difference on every pull. Only files with the root \
                  element abapGit are checked, and only lines that start with a tag.",
    bad_example: "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<abapGit version=\"v1.0.0\">\n    <asx:abap version=\"1.0\">\n    </asx:abap>\n</abapGit>",
    good_example: "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<abapGit version=\"v1.0.0\">\n <asx:abap version=\"1.0\">\n </asx:abap>\n</abapGit>",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct XmlIndentation {}

#[derive(Clone, Copy)]
struct LineStart {
    /// Open elements at the start of the line.
    depth: i32,
    /// The line starts inside a tag, a comment or a CDATA section.
    in_markup: bool,
}

/// Whether the text starts like an abapGit file: an optional declaration,
/// then `<abapGit`.
fn is_abapgit(text: &str) -> bool {
    let mut rest = text;
    if rest.starts_with("<?xml") {
        let Some(end) = rest.find("?>") else { return false };
        rest = rest[end + 2..].trim_start();
    }
    rest.strip_prefix("<abapGit")
        .is_some_and(|r| r.starts_with(|c: char| c == '>' || c.is_whitespace()))
}

/// The `>` that ends the tag at `start`, skipping quoted attribute values.
fn tag_end(raw: &[u8], start: usize) -> Option<usize> {
    let mut quote = None;
    for (j, &c) in raw.iter().enumerate().skip(start + 1) {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'>' => return Some(j),
            None => {}
        }
    }
    None
}

/// The state at the start of each line, like abaplint's scan; `None` when
/// the file is not well formed enough to tell.
fn scan(text: &str) -> Option<Vec<LineStart>> {
    let raw = text.as_bytes();
    let mut starts = vec![LineStart { depth: 0, in_markup: false }];
    let mut depth = 0i32;
    let mut i = 0usize;
    let advance = |starts: &mut Vec<LineStart>, i: &mut usize, end: usize, markup: bool, depth: i32| {
        for (j, &c) in raw.iter().enumerate().take(end).skip(*i) {
            if c == b'\n' {
                starts.push(LineStart { depth, in_markup: markup && j + 1 < end });
            }
        }
        *i = end;
    };
    while i < raw.len() {
        if raw[i] != b'<' {
            let next = text[i..].find('<').map_or(raw.len(), |n| i + n);
            advance(&mut starts, &mut i, next, false, depth);
            continue;
        }
        let rest = &text[i..];
        let close = if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<![CDATA[") {
            "]]>"
        } else if rest.starts_with("<?") {
            "?>"
        } else {
            ">"
        };
        let end = if close == ">" { tag_end(raw, i)? } else { i + rest.find(close)? };
        let tag = &text[i..end + close.len()];
        advance(&mut starts, &mut i, end + close.len(), true, depth);
        if close != ">" || tag.starts_with("<!") {
            continue;
        } else if tag.starts_with("</") {
            depth -= 1;
            if depth < 0 {
                return None;
            }
        } else if !tag.ends_with("/>") {
            depth += 1;
        }
    }
    Some(starts)
}

impl Rule for XmlIndentation {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            files: true,
            ..Interests::NONE
        }
    }

    fn check_file(&self, cx: &mut Context<'_>) {
        if !cx.file.name.is_some_and(|n| n.language == Language::Xml && n.part.is_none()) {
            return;
        }
        let text = cx.text();
        if !is_abapgit(text) {
            return;
        }
        let Some(starts) = scan(text) else { return };
        let mut offset = 0usize;
        for (line, start) in text.split('\n').zip(starts) {
            let line_start = offset;
            offset += line.len() + 1;
            let body = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = body.trim_start_matches([' ', '\t']);
            if start.in_markup || !trimmed.starts_with('<') {
                continue;
            }
            let expected = if trimmed.starts_with("</") { start.depth - 1 } else { start.depth };
            let actual = body.len() - trimmed.len();
            if expected < 0 || body[..actual].bytes().all(|b| b == b' ') && actual == expected as usize {
                continue;
            }
            let span = Span::new(line_start as u32, (line_start + actual) as u32);
            let blanks = " ".repeat(expected as usize);
            let message = format!(
                "Indent by {expected} blank{}, as abapGit writes it",
                if expected == 1 { "" } else { "s" }
            );
            cx.report_with_fix(
                span,
                message,
                Fix::safe("Indent as abapGit does", vec![TextEdit::replace(span, blanks)]),
            );
        }
    }
}

declare_rule!(XmlIndentation);
