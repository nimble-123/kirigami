//! Input decoding, output encoding and position mapping.
//!
//! [`SourceText::decode`] validates UTF-8, strips a byte-order mark and
//! converts every line break to LF. A line break is an LF together with all
//! CRs directly before it (`\r\n`, also `\r\r\n`), so the normalized text never
//! has a CR before an LF and decoding the encoded text again gives the same
//! text. All spans refer to this normalized text. [`SourceText::encode`]
//! restores the byte-order mark, writes every line break in the style of the
//! input's first line break, and restores whether the input ended with a
//! newline.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

/// Why a file could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The input is not valid UTF-8; `offset` is the first invalid byte.
    InvalidUtf8 { offset: usize },
    /// The input is larger than 4 GiB, so its offsets do not fit in a `u32`.
    TooLarge { len: usize },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::InvalidUtf8 { offset } => {
                write!(f, "input is not valid UTF-8 (byte offset {offset})")
            }
            DecodeError::TooLarge { len } => {
                write!(f, "input is too large ({len} bytes, at most 4 GiB)")
            }
        }
    }
}

impl std::error::Error for DecodeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceText {
    text: String,
    bom: bool,
    line_ending: LineEnding,
    final_newline: bool,
    cr_line: Option<u32>,
}

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

impl SourceText {
    /// Decodes the raw bytes of a file.
    pub fn decode(bytes: &[u8]) -> Result<SourceText, DecodeError> {
        if u32::try_from(bytes.len()).is_err() {
            return Err(DecodeError::TooLarge { len: bytes.len() });
        }
        let (bom, body) = match bytes.strip_prefix(BOM) {
            Some(rest) => (true, rest),
            None => (false, bytes),
        };
        let raw = std::str::from_utf8(body).map_err(|e| DecodeError::InvalidUtf8 {
            offset: e.valid_up_to() + if bom { BOM.len() } else { 0 },
        })?;
        let line_ending = match raw.find('\n') {
            Some(i) if i > 0 && raw.as_bytes()[i - 1] == b'\r' => LineEnding::CrLf,
            _ => LineEnding::Lf,
        };
        let text = if raw.contains("\r\n") {
            let mut t = String::with_capacity(raw.len());
            for c in raw.chars() {
                if c == '\n' {
                    while t.ends_with('\r') {
                        t.pop();
                    }
                }
                t.push(c);
            }
            t
        } else {
            raw.to_string()
        };
        let final_newline = text.ends_with('\n');
        let cr_line = if raw.contains('\r') {
            raw.split('\n')
                .position(|l| l.ends_with('\r'))
                .map(|i| i as u32)
        } else {
            None
        };
        Ok(SourceText {
            text,
            bom,
            line_ending,
            final_newline,
            cr_line,
        })
    }

    /// Builds a source from already normalized text (LF line breaks, no
    /// byte-order mark), for example from an editor buffer. Panics if the
    /// text is larger than 4 GiB.
    pub fn from_normalized(text: impl Into<String>) -> SourceText {
        let text = text.into();
        assert!(
            u32::try_from(text.len()).is_ok(),
            "source text larger than 4 GiB"
        );
        let final_newline = text.ends_with('\n');
        SourceText {
            text,
            bom: false,
            line_ending: LineEnding::Lf,
            final_newline,
            cr_line: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn has_bom(&self) -> bool {
        self.bom
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    pub fn has_final_newline(&self) -> bool {
        self.final_newline
    }

    /// The first line (from 0) of the input that ends with a carriage
    /// return, which decoding removes.
    pub fn cr_line(&self) -> Option<u32> {
        self.cr_line
    }

    /// Encodes normalized output text in the conventions of this input.
    pub fn encode(&self, out: &str) -> Vec<u8> {
        let mut body = out.to_string();
        if self.final_newline && !body.ends_with('\n') {
            body.push('\n');
        } else if !self.final_newline && body.ends_with('\n') {
            body.pop();
        }
        // A U+FEFF that is not the input's byte-order mark must not open the
        // output, or the next decode would read it as one.
        if !self.bom && body.starts_with('\u{feff}') {
            body.insert(0, '\n');
        }
        if self.line_ending == LineEnding::CrLf {
            body = body.replace('\n', "\r\n");
        }
        let mut bytes = Vec::with_capacity(body.len() + 3);
        if self.bom {
            bytes.extend_from_slice(BOM);
        }
        bytes.extend_from_slice(body.as_bytes());
        bytes
    }
}

/// A 1-based line and a 1-based column counted in UTF-16 code units (as LSP
/// and SARIF expect), plus the 0-based byte offset in the normalized text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: u32,
    pub column: u32,
    pub offset: u32,
}

/// Maps byte offsets of a text to line and column positions.
#[derive(Debug, Clone)]
pub struct LineIndex<'a> {
    text: &'a str,
    line_starts: Vec<u32>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> LineIndex<'a> {
        let mut line_starts = vec![0];
        line_starts.extend(
            text.bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'\n')
                .map(|(i, _)| i as u32 + 1),
        );
        LineIndex { text, line_starts }
    }

    /// The position of a byte offset. An offset past the end maps to the end;
    /// an offset inside a multi-byte character maps to that character.
    pub fn position(&self, offset: u32) -> Position {
        let offset = offset.min(self.text.len() as u32);
        let line = self.line_of(offset);
        let start = self.line_starts[line] as usize;
        let mut end = offset as usize;
        while !self.text.is_char_boundary(end) {
            end -= 1;
        }
        let column = self.text[start..end].encode_utf16().count() as u32 + 1;
        Position {
            line: line as u32 + 1,
            column,
            offset,
        }
    }

    /// Byte range of the given 0-based line, without its line break.
    pub fn line_range(&self, line: usize) -> std::ops::Range<usize> {
        let start = self.line_starts[line] as usize;
        let end = self
            .line_starts
            .get(line + 1)
            .map(|s| *s as usize - 1)
            .unwrap_or(self.text.len());
        start..end
    }

    /// Text of the given 0-based line, without its line break.
    pub fn line_text(&self, line: usize) -> &'a str {
        &self.text[self.line_range(line)]
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// 0-based line of a byte offset.
    pub fn line_of(&self, offset: u32) -> usize {
        match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        }
    }
}
