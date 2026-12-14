//! The grammar notation and its compiler.
//!
//! Statement grammars are written in a compact notation and compiled once
//! into an arena of [`Node`]s, which the matcher interprets as a PEG: ordered
//! choice, greedy and possessive repetition, backtracking only at choices and
//! optional parts.
//!
//! | Notation | Meaning |
//! |---|---|
//! | `DATA`, `READ-ONLY` | keyword: one word, compared without case |
//! | `'='`, `'('`, `'#'` | punctuation or operator, compared by text |
//! | `<name>` | a named rule from the rule table or a built-in rule |
//! | `a b` | sequence |
//! | `a \| b` | ordered choice |
//! | `[a]` | optional |
//! | `(a)` | group |
//! | `a*`, `a+`, `a?` | repetition, at least one, optional |
//! | `!a` | not followed by `a` (consumes nothing) |
//! | `&a` | followed by `a` (consumes nothing) |
//! | `^` | no blank before the next token (it is glued to the previous one) |
//!
//! A keyword is a word that has no lower-case letter; everything in angle
//! brackets is a rule name.

use super::builtin::Builtin;
use crate::abap::SyntaxKind;
use std::collections::HashMap;

pub(crate) type NodeId = u32;

#[derive(Debug, Clone)]
pub(crate) enum Node {
    Keyword(Box<str>),
    Punct(Box<str>),
    Builtin(Builtin),
    Rule(u32),
    Seq(Box<[NodeId]>),
    Alt(Box<[NodeId]>),
    Opt(NodeId),
    Star(NodeId),
    Plus(NodeId),
    Not(NodeId),
    And(NodeId),
    Glued,
}

/// A named rule: an optional node kind that wraps what it matches, and its
/// body.
#[derive(Debug, Clone)]
pub(crate) struct Rule {
    pub kind: Option<SyntaxKind>,
    pub body: NodeId,
}

#[derive(Debug, Default)]
pub(crate) struct Compiled {
    pub nodes: Vec<Node>,
    pub rules: Vec<Rule>,
    pub by_name: HashMap<&'static str, u32>,
}

impl Compiled {
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    fn push(&mut self, n: Node) -> NodeId {
        self.nodes.push(n);
        (self.nodes.len() - 1) as NodeId
    }

    /// Compiles `text` into a node. Rule references are resolved against
    /// `by_name`, which must already hold every rule name.
    pub fn compile(&mut self, text: &str) -> Result<NodeId, String> {
        let tokens = tokenize(text)?;
        let mut p = DslParser {
            c: self,
            toks: &tokens,
            pos: 0,
        };
        let n = p.alt()?;
        if p.pos != tokens.len() {
            return Err(format!("unexpected {:?} in {text:?}", tokens[p.pos]));
        }
        Ok(n)
    }

    /// The keywords a node can start with, or `None` if it can start with
    /// something that is not a keyword (or with nothing).
    pub fn first_keywords(&self, id: NodeId, out: &mut Vec<String>, depth: u32) -> bool {
        if depth > 64 {
            return false;
        }
        match self.node(id) {
            Node::Keyword(k) => {
                out.push(k.to_string());
                true
            }
            Node::Seq(items) => match items.first() {
                Some(&f) => self.first_keywords(f, out, depth + 1),
                None => false,
            },
            Node::Alt(items) => items
                .iter()
                .all(|&i| self.first_keywords(i, out, depth + 1)),
            Node::Plus(i) => self.first_keywords(*i, out, depth + 1),
            Node::Rule(r) => {
                let body = self.rules[*r as usize].body;
                self.first_keywords(body, out, depth + 1)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Keyword(String),
    Punct(String),
    Rule(String),
    Open(char),
    Close(char),
    Bar,
    Postfix(char),
    Not,
    And,
    Glued,
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            ' ' | '\n' | '\t' => {}
            '\'' => {
                let rest = &text[i + 1..];
                let end = rest
                    .find('\'')
                    .ok_or_else(|| format!("unterminated quote in {text:?}"))?;
                // `''''` would be a quote; not needed by any grammar.
                out.push(Tok::Punct(rest[..end].to_string()));
                for _ in 0..=end {
                    chars.next();
                }
            }
            '<' => {
                let rest = &text[i + 1..];
                let end = rest
                    .find('>')
                    .ok_or_else(|| format!("unterminated rule name in {text:?}"))?;
                out.push(Tok::Rule(rest[..end].to_string()));
                for _ in 0..=end {
                    chars.next();
                }
            }
            '(' | '[' => out.push(Tok::Open(c)),
            ')' | ']' => out.push(Tok::Close(c)),
            '|' => out.push(Tok::Bar),
            '*' | '+' | '?' => out.push(Tok::Postfix(c)),
            '!' => out.push(Tok::Not),
            '&' => out.push(Tok::And),
            '^' => out.push(Tok::Glued),
            _ => {
                let mut end = i + c.len_utf8();
                while let Some(&(j, d)) = chars.peek() {
                    if d.is_ascii_alphanumeric() || matches!(d, '-' | '_' | '/') {
                        end = j + d.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                let word = &text[i..end];
                if word.chars().any(|c| c.is_ascii_lowercase()) {
                    return Err(format!("keyword {word:?} must be upper case in {text:?}"));
                }
                out.push(Tok::Keyword(word.to_string()));
            }
        }
    }
    Ok(out)
}

struct DslParser<'a> {
    c: &'a mut Compiled,
    toks: &'a [Tok],
    pos: usize,
}

impl DslParser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn alt(&mut self) -> Result<NodeId, String> {
        let mut items = vec![self.seq()?];
        while self.peek() == Some(&Tok::Bar) {
            self.pos += 1;
            items.push(self.seq()?);
        }
        Ok(if items.len() == 1 {
            items[0]
        } else {
            self.c.push(Node::Alt(items.into()))
        })
    }

    fn seq(&mut self) -> Result<NodeId, String> {
        let mut items = Vec::new();
        while let Some(t) = self.peek() {
            if matches!(t, Tok::Bar | Tok::Close(_)) {
                break;
            }
            items.push(self.postfix()?);
        }
        if items.is_empty() {
            return Err("empty sequence".into());
        }
        Ok(if items.len() == 1 {
            items[0]
        } else {
            self.c.push(Node::Seq(items.into()))
        })
    }

    fn postfix(&mut self) -> Result<NodeId, String> {
        let mut n = self.prefix()?;
        while let Some(Tok::Postfix(c)) = self.peek() {
            let c = *c;
            self.pos += 1;
            n = self.c.push(match c {
                '*' => Node::Star(n),
                '+' => Node::Plus(n),
                _ => Node::Opt(n),
            });
        }
        Ok(n)
    }

    fn prefix(&mut self) -> Result<NodeId, String> {
        match self.peek() {
            Some(Tok::Not) => {
                self.pos += 1;
                let n = self.prefix()?;
                Ok(self.c.push(Node::Not(n)))
            }
            Some(Tok::And) => {
                self.pos += 1;
                let n = self.prefix()?;
                Ok(self.c.push(Node::And(n)))
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<NodeId, String> {
        let t = self.peek().cloned().ok_or("unexpected end")?;
        self.pos += 1;
        match t {
            Tok::Keyword(k) => Ok(self.c.push(Node::Keyword(k.into()))),
            Tok::Punct(p) => Ok(self.c.push(Node::Punct(p.into()))),
            Tok::Glued => Ok(self.c.push(Node::Glued)),
            Tok::Rule(name) => {
                if let Some(b) = Builtin::from_name(&name) {
                    Ok(self.c.push(Node::Builtin(b)))
                } else if let Some(&r) = self.c.by_name.get(name.as_str()) {
                    Ok(self.c.push(Node::Rule(r)))
                } else {
                    Err(format!("unknown rule <{name}>"))
                }
            }
            Tok::Open(open) => {
                let inner = self.alt()?;
                let close = if open == '(' { ')' } else { ']' };
                if self.peek() != Some(&Tok::Close(close)) {
                    return Err(format!("missing {close}"));
                }
                self.pos += 1;
                Ok(if open == '[' {
                    self.c.push(Node::Opt(inner))
                } else {
                    inner
                })
            }
            other => Err(format!("unexpected {other:?}")),
        }
    }
}
