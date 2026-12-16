//! `select_performance`: `ENDSELECT` and `SELECT *`.

use crate::util::{node_span, token_span, with_file_typer};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, declare_rule};
use abap_syntax::{Severity, Span};
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use kirigami_semantic::types::Type;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "select_performance",
    title: "SELECT performance",
    group: Group::Performance,
    tags: &[],
    severity: Severity::Error,
    description: "Reports `ENDSELECT` loops (option end_select), not when the `SELECT` has \
                  `PACKAGE SIZE`, and `SELECT *` (option select_star), not with `INTO` or \
                  `APPENDING CORRESPONDING FIELDS OF` and not on a single table of the project \
                  with at most `star_okay_if_few_columns` columns.",
    bad_example: "SELECT field1, field2 FROM table\n    INTO @DATA(structure) UP TO 1 ROWS ORDER BY field3 DESCENDING.\nENDSELECT.",
    good_example: "SELECT field1, field2 FROM table UP TO 1 ROWS\n  INTO TABLE @DATA(table) ORDER BY field3 DESCENDING.",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc {
            name: "end_select",
            description: "Report `ENDSELECT`.",
        },
        OptionDoc {
            name: "select_star",
            description: "Report `SELECT *`.",
        },
        OptionDoc {
            name: "star_okay_if_few_columns",
            description: "`SELECT *` is fine on a known table with at most this many columns.",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SelectPerformance {
    pub end_select: bool,
    pub select_star: bool,
    pub star_okay_if_few_columns: usize,
}

impl Default for SelectPerformance {
    fn default() -> Self {
        SelectPerformance {
            end_select: true,
            select_star: true,
            star_okay_if_few_columns: 10,
        }
    }
}

fn words(node: &kirigami_parser::abap::SyntaxNode) -> String {
    let mut out = String::new();
    for t in node.descendants_with_tokens().filter_map(|e| e.into_token()) {
        if t.kind().is_trivia() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&t.text().to_ascii_uppercase());
    }
    out
}

impl Rule for SelectPerformance {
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
        let mut out: Vec<(Span, String)> = Vec::new();
        if self.end_select {
            for block in file.syntax().descendants().filter(|n| n.kind() == K::SelectBlock) {
                if block.ancestors().skip(1).any(|a| a.kind() == K::SelectBlock) {
                    continue;
                }
                let Some(select) = block.children().find(|n| n.kind() == K::SelectStmt) else { continue };
                if words(&select).contains("PACKAGE SIZE") {
                    continue;
                }
                out.push((node_span(&select), "Avoid use of ENDSELECT".to_string()));
            }
        }
        if self.select_star {
            let limit = self.star_okay_if_few_columns;
            let stars = with_file_typer(cx, file, |ft| {
                let mut stars = Vec::new();
                for s in file.syntax().descendants().filter(|n| n.kind() == K::SelectStmt) {
                    let concat = words(&s);
                    if !(concat.starts_with("SELECT * ") || concat.starts_with("SELECT SINGLE * "))
                        || concat.contains(" INTO CORRESPONDING FIELDS OF ")
                        || concat.contains(" APPENDING CORRESPONDING FIELDS OF ")
                    {
                        continue;
                    }
                    let tables: Vec<_> = s
                        .descendants()
                        .filter(|n| n.kind() == K::SqlSource)
                        .filter_map(|n| n.children().find(|c| c.kind() == K::TypeName))
                        .collect();
                    // With FOR ALL ENTRIES abaplint opens a scope at the SELECT after
                    // resolving the table and finds no table reference in it.
                    let fae = concat.contains(" FOR ALL ENTRIES ");
                    if let [table] = tables.as_slice()
                        && !fae
                    {
                        let name = table.text().to_string().trim().to_ascii_uppercase();
                        if ft.typer.registry.find("TABL", &name).is_some()
                            && let Type::Structure(st) = ft.typer.ddic.lookup_table_or_view(&name)
                            && st.len() <= limit
                        {
                            continue;
                        }
                    }
                    let Some(first) = s.first_token() else { continue };
                    stars.push((token_span(&first), "Avoid use of SELECT *".to_string()));
                }
                stars
            });
            out.extend(stars);
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(SelectPerformance);
