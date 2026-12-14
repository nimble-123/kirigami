//! Pragmas (`##NAME[p1][p2]`) and pseudo-comments (`"#EC NAME`), the two
//! ways ABAP code suppresses a check.
//!
//! Names are compared without regard to case: [`Pragma::is`] and
//! [`pseudo_comment_codes`] leave the original spelling in place.

/// A pragma token, split into name and parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pragma<'a> {
    /// The name without `##`, for example `NEEDED`.
    pub name: &'a str,
    /// The raw parameter text: everything after the name, for example
    /// `[TEXT][X]`, or empty.
    raw_params: &'a str,
}

impl<'a> Pragma<'a> {
    /// Parses the text of a pragma token. Returns `None` if the text does not
    /// start with `##`.
    pub fn parse(text: &'a str) -> Option<Pragma<'a>> {
        let rest = text.strip_prefix("##")?;
        let n = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        Some(Pragma {
            name: &rest[..n],
            raw_params: &rest[n..],
        })
    }

    /// Whether this pragma has the given name, ignoring case.
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// The parameters: `##SHADOW[TEXT][X]` gives `TEXT` and `X`. An empty
    /// parameter `[]` gives an empty string.
    pub fn params(&self) -> impl Iterator<Item = &'a str> + 'a {
        let raw = self.raw_params;
        raw.split_inclusive(']')
            .filter_map(|p| p.strip_prefix('[')?.strip_suffix(']'))
    }
}

/// The codes of all pseudo-comments in a comment: `"#EC NOTEXT "#EC NEEDED`
/// gives `NOTEXT` and `NEEDED`. Text after a code is ignored.
pub fn pseudo_comment_codes(comment: &str) -> impl Iterator<Item = &str> {
    comment.split("\"#EC").skip(1).filter_map(|part| {
        let part = part.trim_start_matches([' ', '\t']);
        let n = part
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        (n > 0).then(|| &part[..n])
    })
}
