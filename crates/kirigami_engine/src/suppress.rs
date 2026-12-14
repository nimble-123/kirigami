//! Suppression of findings through pragmas and pseudo comments (FR-12).
//!
//! A rule names its pragma (`##NEEDED`) and pseudo comment (`"#EC NEEDED`)
//! in its metadata, as abaplint does. A finding is dropped if the statement
//! it starts in carries one of them; for a part of a chained statement the
//! pragmas of the shared head count as well.

use abap_syntax::pragma::{Pragma, pseudo_comment_codes};
use kirigami_parser::TextSize;
use kirigami_parser::abap::{self, ast::AstNode as _, ast::ChainStmt, ast::Statement};
use kirigami_rules::{Finding, Meta};

pub(crate) fn suppressed(finding: &Finding, meta: &Meta, parse: &abap::Parse) -> bool {
    let (pragma, pseudo) = (meta.pragma, meta.pseudo_comment);
    if pragma.is_none() && pseudo.is_none() {
        return false;
    }
    let root = parse.syntax();
    let offset = TextSize::from(finding.span.start);
    if offset > root.text_range().end() {
        return false;
    }
    let Some(token) = root.token_at_offset(offset).right_biased() else {
        return false;
    };
    // a finding in the head of a chained statement belongs to its parts,
    // which share the head's pragmas
    let stmt = token
        .parent_ancestors()
        .find_map(Statement::cast)
        .or_else(|| {
            token
                .parent_ancestors()
                .find_map(ChainStmt::cast)
                .and_then(|c| c.parts().next())
        });
    let Some(stmt) = stmt else {
        return false;
    };
    if let Some(name) = pragma {
        let has = stmt
            .pragmas()
            .iter()
            .any(|t| Pragma::parse(t.text()).is_some_and(|p| p.is(name)));
        if has {
            return true;
        }
    }
    if let Some(code) = pseudo {
        let has = stmt
            .pseudo_comments()
            .iter()
            .any(|t| pseudo_comment_codes(t.text()).any(|c| c.eq_ignore_ascii_case(code)));
        if has {
            return true;
        }
    }
    false
}
