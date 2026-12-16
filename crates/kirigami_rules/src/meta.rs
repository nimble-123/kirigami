//! Metadata of a rule.

use abap_syntax::Severity;

/// The main group of a rule, after abaplint's tags (see
/// `docs/rules/abaplint-catalog.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Syntax,
    Styleguide,
    Naming,
    Whitespace,
    Performance,
    Security,
    Upport,
    Downport,
    Experimental,
    /// Rules abaplint gives none of the tags above.
    Other,
}

impl Group {
    pub fn as_str(self) -> &'static str {
        match self {
            Group::Syntax => "syntax",
            Group::Styleguide => "styleguide",
            Group::Naming => "naming",
            Group::Whitespace => "whitespace",
            Group::Performance => "performance",
            Group::Security => "security",
            Group::Upport => "upport",
            Group::Downport => "downport",
            Group::Experimental => "experimental",
            Group::Other => "other",
        }
    }
}

/// Further properties of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tag {
    /// The rule needs only the file it checks.
    SingleFile,
    /// The rule can offer a fix.
    Quickfix,
    /// The rule follows the Clean ABAP styleguide.
    Styleguide,
    /// The rule checks whitespace.
    Whitespace,
    /// The rule checks how the source is written down (line lengths,
    /// keyword case, line breaks); it does not see macro expansions.
    Layout,
}

impl Tag {
    pub fn as_str(self) -> &'static str {
        match self {
            Tag::SingleFile => "single_file",
            Tag::Quickfix => "quickfix",
            Tag::Styleguide => "styleguide",
            Tag::Whitespace => "whitespace",
            Tag::Layout => "layout",
        }
    }
}

/// An option of a rule, for documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionDoc {
    pub name: &'static str,
    pub description: &'static str,
}

/// What a rule is, for configuration, documentation and output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meta {
    /// The ID, as in abaplint: `line_length`.
    pub id: &'static str,
    pub title: &'static str,
    pub group: Group,
    pub tags: &'static [Tag],
    /// Severity unless the configuration says otherwise.
    pub severity: Severity,
    /// Short description, one or two sentences.
    pub description: &'static str,
    /// Code the rule reports, and code it accepts; empty if none.
    pub bad_example: &'static str,
    pub good_example: &'static str,
    /// Pragma that suppresses a finding on its statement, without `##`.
    pub pragma: Option<&'static str>,
    /// Pseudo comment code that suppresses a finding, without `"#EC`.
    pub pseudo_comment: Option<&'static str>,
    pub options: &'static [OptionDoc],
}

impl Meta {
    /// Whether the rule checks the layout of the source: rules of the
    /// whitespace group and rules tagged [`Tag::Whitespace`] or
    /// [`Tag::Layout`]. The engine runs them on the source as written,
    /// the others on the source with its macro calls expanded.
    pub fn checks_layout(&self) -> bool {
        self.group == Group::Whitespace
            || self.tags.contains(&Tag::Whitespace)
            || self.tags.contains(&Tag::Layout)
    }
}
