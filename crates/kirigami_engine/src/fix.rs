//! `kirigami fix`: applies the safe fixes of a run (FR-14).
//!
//! A round checks all files, takes the safe fixes of each file in the order
//! of their findings and drops every fix whose edits overlap an edit taken
//! before. The fixed text is parsed again; a file whose fixed text has more
//! syntax errors than before keeps its text and gets no further fixes.
//! Rounds repeat until no fix applies any more, at most [`MAX_ROUNDS`] times,
//! so that a second `fix` changes nothing (QS-7).

use crate::config::Config;
use crate::run::{Input, Report, check, syntax_errors};
use abap_syntax::{SourceText, Span};
use kirigami_rules::{Fix, TextEdit};
use std::collections::{BTreeMap, BTreeSet};

/// The most rounds of one `fix`.
pub const MAX_ROUNDS: usize = 10;

/// A file that `fix` changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedFile {
    /// The path as it is reported, as in [`Input::path`].
    pub path: String,
    /// The bytes before the fixes.
    pub original: Vec<u8>,
    /// The bytes after the fixes, in the encoding of the original (byte-order
    /// mark, line ending and final newline).
    pub fixed: Vec<u8>,
    /// How many fixes were applied.
    pub applied: usize,
}

/// The result of `fix`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FixOutcome {
    /// The changed files, sorted by path.
    pub files: Vec<FixedFile>,
    /// The findings that remain after the fixes.
    pub report: Report,
}

impl FixOutcome {
    /// The number of applied fixes over all files.
    pub fn applied(&self) -> usize {
        self.files.iter().map(|f| f.applied).sum()
    }
}

/// Edits of one text that do not overlap, collected fix by fix.
#[derive(Debug, Default)]
struct EditSet {
    edits: Vec<TextEdit>,
    /// The spans of `edits`, start to end; at most one per start, as edits
    /// with the same start overlap.
    spans: BTreeMap<u32, u32>,
}

impl EditSet {
    /// Whether the edit overlaps one in the set. Two edits overlap when
    /// their ranges intersect or when they start at the same offset (two
    /// insertions there have no defined order).
    fn overlaps(&self, edit: &TextEdit) -> bool {
        let b = edit.span;
        if self.spans.contains_key(&b.start) {
            return true;
        }
        // the taken spans do not overlap, so only the neighbours matter
        let before = self
            .spans
            .range(..b.start)
            .next_back()
            .is_some_and(|(_, &end)| b.start < end);
        let after = self
            .spans
            .range(b.start + 1..)
            .next()
            .is_some_and(|(&start, _)| start < b.end);
        before || after
    }

    fn insert(&mut self, edit: TextEdit) {
        self.spans.insert(edit.span.start, edit.span.end);
        self.edits.push(edit);
    }

    /// Takes the fix if none of its edits overlaps an edit taken before.
    fn take(&mut self, fix: &Fix) -> bool {
        let mut own = EditSet::default();
        for e in &fix.edits {
            if self.overlaps(e) || own.overlaps(e) {
                return false;
            }
            own.insert(e.clone());
        }
        for e in own.edits {
            self.insert(e);
        }
        true
    }
}

/// Applies edits that do not overlap to a text; edits outside the text are
/// clamped to it.
pub fn apply_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut sorted: Vec<&TextEdit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.span.start, e.span.end));
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    for e in sorted {
        let start = clamp_boundary(text, (e.span.start as usize).max(at));
        let end = clamp_boundary(text, (e.span.end as usize).max(start));
        out.push_str(&text[at..start]);
        out.push_str(&e.replacement);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

fn clamp_boundary(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

struct State {
    source: Option<SourceText>,
    text: String,
    errors: usize,
    applied: usize,
    frozen: bool,
}

/// Checks the files, applies the safe fixes and checks again until nothing
/// changes. Files of dependencies are read, never fixed.
pub fn fix(config: &Config, mut inputs: Vec<Input>) -> FixOutcome {
    let mut states: BTreeMap<String, State> = BTreeMap::new();
    for input in inputs.iter().filter(|i| !i.dependency) {
        let source = SourceText::decode(&input.bytes).ok();
        let text = source
            .as_ref()
            .map(|s| s.text().to_string())
            .unwrap_or_default();
        let errors = source.as_ref().map_or(0, |s| syntax_errors(&input.path, s));
        states.insert(
            input.path.clone(),
            State {
                source,
                text,
                errors,
                applied: 0,
                frozen: false,
            },
        );
    }
    let originals: BTreeMap<String, Vec<u8>> = inputs
        .iter()
        .filter(|i| !i.dependency)
        .map(|i| (i.path.clone(), i.bytes.clone()))
        .collect();

    let mut report = check(config, inputs.clone());
    for _ in 0..MAX_ROUNDS {
        let mut per_file: BTreeMap<usize, (EditSet, usize)> = BTreeMap::new();
        for d in &report.diagnostics {
            let Some(fix) = d.fix.as_ref().filter(|f| f.safe && !f.edits.is_empty()) else {
                continue;
            };
            let path = &report.files[d.file].path;
            if states
                .get(path)
                .is_none_or(|s| s.frozen || s.source.is_none())
            {
                continue;
            }
            let (set, count) = per_file.entry(d.file).or_default();
            if set.take(fix) {
                *count += 1;
            }
        }
        let mut changed = BTreeSet::new();
        for (file, (set, count)) in per_file {
            let path = &report.files[file].path;
            let Some(state) = states.get_mut(path) else {
                continue;
            };
            let fixed = apply_edits(&state.text, &set.edits);
            if fixed == state.text {
                continue;
            }
            let errors = syntax_errors(path, &SourceText::from_normalized(fixed.clone()));
            if errors > state.errors {
                state.frozen = true;
                continue;
            }
            state.text = fixed;
            state.errors = errors;
            state.applied += count;
            changed.insert(path.clone());
        }
        if changed.is_empty() {
            break;
        }
        for input in inputs
            .iter_mut()
            .filter(|i| changed.contains(&i.path) && !i.dependency)
        {
            if let Some(state) = states.get(&input.path)
                && let Some(source) = &state.source
            {
                input.bytes = source.encode(&state.text);
            }
        }
        report = check(config, inputs.clone());
    }

    let files = states
        .into_iter()
        .filter(|(_, s)| s.applied > 0)
        .filter_map(|(path, s)| {
            let original = originals.get(&path)?.clone();
            let fixed = s.source.as_ref()?.encode(&s.text);
            (fixed != original).then_some(FixedFile {
                path,
                original,
                fixed,
                applied: s.applied,
            })
        })
        .collect();
    FixOutcome { files, report }
}

/// The span of all edits of a fix, for editors that show where it applies.
pub fn fix_span(fix: &Fix) -> Option<Span> {
    let start = fix.edits.iter().map(|e| e.span.start).min()?;
    let end = fix.edits.iter().map(|e| e.span.end).max()?;
    Some(Span::new(start, end))
}
