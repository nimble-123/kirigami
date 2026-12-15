//! `7bit_ascii`: characters outside 7-bit ASCII. The file is named
//! `seven_bit_ascii.rs` because a module name cannot start with a digit.

use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "7bit_ascii",
    title: "Check for 7bit ascii",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Only allows characters from the 7-bit ASCII set in `.abap` and `.asddls` \
                  files: reports the first other character of each line, and a carriage \
                  return that is not at the end of its line.",
    bad_example: "WRITE '뽑'.",
    good_example: "WRITE cl_abap_conv_in_ce=>uccp( 'BF51' ).",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SevenBitAscii {}

impl Rule for SevenBitAscii {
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
        let path = cx.file.path;
        if !(path.ends_with(".abap") || path.ends_with(".asddls")) {
            return;
        }
        let text = cx.text();
        let mut findings = Vec::new();
        let mut start = 0usize;
        for row in text.split('\n') {
            // abaplint matches U+007F to U+FFFF; characters beyond are two
            // UTF-16 units of that range
            if let Some((i, c)) = row.char_indices().find(|&(_, c)| c >= '\u{7f}') {
                let at = (start + i) as u32;
                findings.push((Span::new(at, at + c.len_utf8() as u32), "Contains non 7 bit ascii character"));
            }
            // abaplint's /\r.+$/: "." matches no line terminator
            let dangling = row.match_indices('\r').map(|(i, _)| i).find(|&i| {
                let rest = &row[i + 1..];
                !rest.is_empty() && !rest.contains(['\r', '\u{2028}', '\u{2029}'])
            });
            if let Some(i) = dangling {
                let at = (start + i) as u32;
                findings.push((Span::new(at, at + 1), "Dangling carriage return"));
            }
            start += row.len() + 1;
        }
        for (span, message) in findings {
            cx.report(span, message);
        }
    }
}

declare_rule!(SevenBitAscii);
