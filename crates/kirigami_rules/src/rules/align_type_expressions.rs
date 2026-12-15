//! `align_type_expressions`: `TYPE` of method parameters, event
//! parameters and structure components in one column.

use crate::util::{global_class, is_exception_class};
use crate::{Context, Fix, Group, Interests, Meta, OptionDoc, Rule, Tag, TextEdit, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use kirigami_parser::abap::{SyntaxKind as K, SyntaxNode, SyntaxToken};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "align_type_expressions",
    title: "Align TYPE expressions",
    group: Group::Whitespace,
    tags: &[Tag::SingleFile, Tag::Whitespace, Tag::Quickfix],
    severity: Severity::Warning,
    description: "Align TYPE expressions in statements: method and event parameters, and the \
                  components of TYPES BEGIN OF (structures with INCLUDE TYPE are left out). \
                  Note that Clean ABAP does not recommend aligning TYPE clauses.",
    bad_example: "TYPES: BEGIN OF foo,\n         bar TYPE i,\n         foobar TYPE i,\n       END OF foo.",
    good_example: "TYPES: BEGIN OF foo,\n         bar    TYPE i,\n         foobar TYPE i,\n       END OF foo.",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc { name: "ignore_exceptions", description: "Ignore global exception classes (default on)." }],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AlignTypeExpressions {
    #[serde(alias = "ignoreExceptions")]
    pub ignore_exceptions: bool,
}

impl Default for AlignTypeExpressions {
    fn default() -> AlignTypeExpressions {
        AlignTypeExpressions { ignore_exceptions: true }
    }
}

/// A field to align: where its name ends and where `TYPE` starts.
struct Field {
    name_end: u32,
    after: u32,
}

fn direct_tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .collect()
}

fn is_type_keyword(t: &SyntaxToken) -> bool {
    t.kind() == K::Keyword && (t.text().eq_ignore_ascii_case("TYPE") || t.text().eq_ignore_ascii_case("LIKE"))
}

/// The field of the tokens: the token before the first `TYPE`/`LIKE` ends
/// the name.
fn field_of(tokens: &[SyntaxToken]) -> Option<Field> {
    let i = tokens.iter().position(is_type_keyword).filter(|&i| i > 0)?;
    Some(Field {
        name_end: tokens[i - 1].text_range().end().into(),
        after: tokens[i].text_range().start().into(),
    })
}

/// The components of a structure, from `BEGIN OF` to its `END OF`.
#[derive(Default)]
struct Structure {
    fields: Vec<Field>,
    include: bool,
    enumeration: bool,
}

impl AlignTypeExpressions {
    fn check(&self, fields: &[Field], cx: &mut Context<'_>, out: &mut Vec<(Span, String, TextEdit)>) {
        let lines = &cx.file.lines;
        let mut rows = std::collections::HashSet::new();
        for f in fields {
            if !rows.insert(lines.position(f.after).line) {
                return;
            }
        }
        let Some(column) = fields.iter().map(|f| lines.position(f.name_end).column + 1).max() else {
            return;
        };
        for f in fields {
            let at = lines.position(f.after).column;
            if at == column {
                continue;
            }
            let edit = if at < column {
                TextEdit::insert(f.after, " ".repeat((column - at) as usize))
            } else {
                TextEdit::delete(Span::new(f.after - (at - column), f.after))
            };
            out.push((Span::empty(f.after), format!("Align TYPE expressions to column {column}"), edit));
        }
    }
}

impl Rule for AlignTypeExpressions {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn interests(&self) -> Interests {
        Interests {
            abap: true,
            ..Interests::NONE
        }
    }

    fn check_abap(&self, file: &SourceFile, cx: &mut Context<'_>) {
        if cx.file.name.is_some_and(|n| n.object_type == "CLAS") {
            match global_class(cx) {
                None => return,
                Some(def) if self.ignore_exceptions && is_exception_class(cx.registry, def) => return,
                Some(_) => {}
            }
        }
        let mut out = Vec::new();
        // TYPES BEGIN OF … END OF, nested structures on their own
        let mut stack: Vec<Structure> = Vec::new();
        let mut types = Vec::new();
        let mut methods = Vec::new();
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            let node = stmt.syntax();
            match node.kind() {
                K::TypesStmt => {
                    let Some(decl) = node.children().find(|n| n.kind() == K::Declaration) else { continue };
                    let tokens = direct_tokens(&decl);
                    let word = |i: usize| tokens.get(i).map(|t| t.text().to_ascii_uppercase()).unwrap_or_default();
                    let of = word(1) == "OF";
                    match word(0).as_str() {
                        "BEGIN" if of => stack.push(Structure {
                            enumeration: matches!(word(2).as_str(), "ENUM" | "MESH"),
                            ..Structure::default()
                        }),
                        "END" if of => {
                            if let Some(g) = stack.pop()
                                && !g.include
                                && !g.enumeration
                            {
                                types.push(g.fields);
                            }
                        }
                        "INCLUDE" => {
                            if let Some(g) = stack.last_mut() {
                                g.include = true;
                            }
                        }
                        _ => {
                            let Some(g) = stack.last_mut() else { continue };
                            // the name, with a length `(n)`, then the next token
                            let mut i = 1;
                            if tokens.get(1).is_some_and(|t| t.kind() == K::LParen)
                                && let Some(close) = tokens.iter().position(|t| t.kind() == K::RParen)
                            {
                                i = close + 1;
                            }
                            if let Some(next) = tokens.get(i) {
                                g.fields.push(Field {
                                    name_end: tokens[i - 1].text_range().end().into(),
                                    after: next.text_range().start().into(),
                                });
                            }
                        }
                    }
                }
                K::IncludeTypeStmt => {
                    if let Some(g) = stack.last_mut() {
                        g.include = true;
                    }
                }
                K::MethodsStmt | K::ClassMethodsStmt | K::EventsStmt | K::ClassEventsStmt => {
                    let mut fields: Vec<Field> = node
                        .children()
                        .filter(|n| n.kind() == K::Parameter)
                        .filter_map(|p| field_of(&direct_tokens(&p)))
                        .collect();
                    let tokens = direct_tokens(node);
                    if let Some(r) = tokens.iter().position(|t| t.text().eq_ignore_ascii_case("RETURNING"))
                        && let Some(f) = field_of(&tokens[r..])
                    {
                        fields.push(f);
                    }
                    methods.push(fields);
                }
                _ => {}
            }
        }
        for fields in types.iter().chain(&methods) {
            self.check(fields, cx, &mut out);
        }
        for (span, message, edit) in out {
            cx.report_with_fix(span, message, Fix::safe("Align the TYPE expressions", vec![edit]));
        }
    }
}

declare_rule!(AlignTypeExpressions);
