//! Settings of a run that rules may read.

use std::fmt;
use std::str::FromStr;

/// The ABAP language version (SAP_BASIS release).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Version {
    V750,
    V751,
    V752,
    V753,
    V754,
    V755,
    V756,
    V757,
    V758,
    #[default]
    V816,
}

impl Version {
    pub const ALL: &'static [Version] = &[
        Version::V750,
        Version::V751,
        Version::V752,
        Version::V753,
        Version::V754,
        Version::V755,
        Version::V756,
        Version::V757,
        Version::V758,
        Version::V816,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Version::V750 => "v750",
            Version::V751 => "v751",
            Version::V752 => "v752",
            Version::V753 => "v753",
            Version::V754 => "v754",
            Version::V755 => "v755",
            Version::V756 => "v756",
            Version::V757 => "v757",
            Version::V758 => "v758",
            Version::V816 => "v816",
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(s: &str) -> Result<Version, String> {
        Version::ALL
            .iter()
            .copied()
            .find(|v| v.as_str().eq_ignore_ascii_case(s))
            .ok_or_else(|| {
                let known: Vec<&str> = Version::ALL.iter().map(|v| v.as_str()).collect();
                format!(
                    "unknown version `{s}`, expected one of {}",
                    known.join(", ")
                )
            })
    }
}

/// The default of [`Settings::error_namespace`], as in abaplint.
pub const DEFAULT_ERROR_NAMESPACE: &str = "^(Z|Y|LCL_|TY_|LIF_)";

/// A regular expression for the names of the project's own objects
/// (abaplint's `syntax.errorNamespace`), matched case-insensitively.
#[derive(Debug, Clone)]
pub struct Namespace {
    source: String,
    regex: regex::Regex,
}

impl Namespace {
    pub fn new(source: &str) -> Result<Namespace, String> {
        let regex = regex::RegexBuilder::new(source)
            .case_insensitive(true)
            .build()
            .map_err(|e| format!("invalid error_namespace `{source}`: {e}"))?;
        Ok(Namespace {
            source: source.to_string(),
            regex,
        })
    }

    /// Whether a name belongs to the project's own namespace.
    pub fn contains(&self, name: &str) -> bool {
        self.regex.is_match(name)
    }

    pub fn as_str(&self) -> &str {
        &self.source
    }
}

impl Default for Namespace {
    fn default() -> Namespace {
        Namespace::new(DEFAULT_ERROR_NAMESPACE).expect("the default namespace is valid")
    }
}

impl PartialEq for Namespace {
    fn eq(&self, other: &Namespace) -> bool {
        self.source == other.source
    }
}

impl Eq for Namespace {}

/// Settings of a run that apply to all rules.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub version: Version,
    /// ABAP Cloud (language version "ABAP for Cloud Development").
    pub cloud: bool,
    /// The names of the project's own objects; rules that look for missing
    /// objects only report names in it.
    pub error_namespace: Namespace,
}
