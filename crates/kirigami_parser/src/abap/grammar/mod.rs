//! The ABAP statement grammar: notation, rules and their compiled form.

pub(crate) mod builtin;
pub(crate) mod dsl;
mod rules;

use crate::abap::SyntaxKind;
use dsl::{Compiled, NodeId, Rule};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The compiled grammar with an index from the first keyword of a statement
/// to the statement grammars that can start with it.
#[derive(Debug)]
pub(crate) struct Grammar {
    pub compiled: Compiled,
    pub statements: Vec<(SyntaxKind, NodeId)>,
    by_keyword: HashMap<String, Vec<usize>>,
    general: Vec<usize>,
}

impl Grammar {
    fn build(table: &[(SyntaxKind, &str)]) -> Result<Grammar, String> {
        let mut compiled = Compiled::default();
        let all_rules = rules::RULES.iter().chain(rules::MORE_RULES);
        for (i, &(name, kind, _)) in all_rules.clone().enumerate() {
            if compiled.by_name.insert(name, i as u32).is_some() {
                return Err(format!("rule <{name}> is defined twice"));
            }
            compiled.rules.push(Rule { kind, body: 0 });
        }
        for (i, &(name, _, text)) in all_rules.enumerate() {
            let body = compiled
                .compile(text)
                .map_err(|e| format!("rule <{name}>: {e}"))?;
            compiled.rules[i].body = body;
        }
        let mut statements = Vec::new();
        let mut by_keyword: HashMap<String, Vec<usize>> = HashMap::new();
        let mut general = Vec::new();
        for (i, &(kind, text)) in table.iter().enumerate() {
            let root = compiled
                .compile(text)
                .map_err(|e| format!("statement {kind:?}: {e}"))?;
            statements.push((kind, root));
            let mut first = Vec::new();
            if compiled.first_keywords(root, &mut first, 0) {
                first.sort();
                first.dedup();
                for k in first {
                    by_keyword.entry(k).or_default().push(i);
                }
            } else {
                general.push(i);
            }
        }
        Ok(Grammar {
            compiled,
            statements,
            by_keyword,
            general,
        })
    }

    /// The statement grammars to try for a statement whose first word is
    /// `word`, in order: those that start with it as a keyword, then those
    /// that start with something else.
    pub fn candidates(&self, word: Option<&str>) -> impl Iterator<Item = usize> + '_ {
        let keyed = word
            .and_then(|w| self.by_keyword.get(&w.to_ascii_uppercase()))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        keyed.iter().chain(self.general.iter()).copied()
    }

    /// Whether statement grammar `i` starts with the keyword `word`.
    pub fn starts_with_keyword(&self, i: usize, word: &str) -> bool {
        self.by_keyword
            .get(&word.to_ascii_uppercase())
            .is_some_and(|v| v.contains(&i))
    }
}

fn compiled(table: &[(SyntaxKind, &str)]) -> Grammar {
    match Grammar::build(table) {
        Ok(g) => g,
        // The grammar is a constant of this crate; a test compiles it, so
        // this cannot happen in a released build.
        Err(e) => panic!("invalid ABAP grammar: {e}"),
    }
}

/// The grammar of ABAP programs, compiled on first use.
pub(crate) fn grammar() -> &'static Grammar {
    static GRAMMAR: OnceLock<Grammar> = OnceLock::new();
    GRAMMAR.get_or_init(|| compiled(rules::STATEMENTS))
}

/// The grammar of dynpro flow logic, compiled on first use.
pub(crate) fn flow_grammar() -> &'static Grammar {
    static GRAMMAR: OnceLock<Grammar> = OnceLock::new();
    GRAMMAR.get_or_init(|| compiled(rules::FLOW_STATEMENTS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_compiles() {
        for table in [rules::STATEMENTS, rules::FLOW_STATEMENTS] {
            if let Err(e) = Grammar::build(table) {
                panic!("{e}");
            }
        }
    }

    #[test]
    fn every_statement_kind_has_a_grammar() {
        let g = grammar();
        let flow = flow_grammar();
        let missing: Vec<_> = SyntaxKind::ALL
            .iter()
            .filter(|k| k.is_statement())
            .filter(|k| {
                !matches!(
                    k,
                    SyntaxKind::UnknownStmt | SyntaxKind::MacroCallStmt | SyntaxKind::EmptyStmt
                )
            })
            .filter(|k| !g.statements.iter().any(|(s, _)| s == *k))
            .filter(|k| !flow.statements.iter().any(|(s, _)| s == *k))
            .collect();
        assert!(missing.is_empty(), "no grammar for {missing:?}");
    }
}
