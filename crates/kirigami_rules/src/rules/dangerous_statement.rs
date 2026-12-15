//! `dangerous_statement`: potentially dangerous statements such as
//! `EXEC SQL`, `GENERATE SUBROUTINE POOL` or dynamic SQL.

use crate::util::{is_plain_modify_from, statement_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "dangerous_statement",
    title: "Dangerous statement",
    group: Group::Security,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Detects potentially dangerous statements. Dynamic SQL: typically ABAP logic does not \
                  need dynamic SQL, and dynamic SQL can create SQL injection problems.",
    bad_example: "SELECT * FROM (lv_table_name) INTO TABLE @DATA(lt_rows).",
    good_example: "SELECT * FROM zknown_table INTO TABLE @DATA(lt_rows).",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "exec_sql", description: "Detects EXEC SQL (default on)." },
        OptionDoc { name: "kernel_call", description: "Detects kernel calls, `CALL 'C_…'` (default on)." },
        OptionDoc { name: "system_call", description: "Detects SYSTEM-CALL (default on)." },
        OptionDoc { name: "insert_report", description: "Detects INSERT REPORT (default on)." },
        OptionDoc { name: "generate_dynpro", description: "Detects GENERATE DYNPRO (default on)." },
        OptionDoc { name: "generate_report", description: "Detects GENERATE REPORT (default on)." },
        OptionDoc { name: "generate_subroutine", description: "Detects GENERATE SUBROUTINE POOL (default on)." },
        OptionDoc { name: "delete_report", description: "Detects DELETE REPORT (default on)." },
        OptionDoc { name: "delete_textpool", description: "Detects DELETE TEXTPOOL (default on)." },
        OptionDoc { name: "insert_textpool", description: "Detects INSERT TEXTPOOL (default on)." },
        OptionDoc { name: "delete_dynpro", description: "Detects DELETE DYNPRO (default on)." },
        OptionDoc { name: "export_dynpro", description: "Detects EXPORT DYNPRO (default on)." },
        OptionDoc { name: "editor_call_for_report", description: "Detects EDITOR-CALL FOR REPORT (default on)." },
        OptionDoc { name: "dynamic_sql", description: "Detects dynamic SELECT, UPDATE, DELETE, INSERT and MODIFY (default on)." },
        OptionDoc {
            name: "ignore_rap_query_provider",
            description: "Ignore dynamic SQL in implementations of IF_RAP_QUERY_PROVIDER~SELECT (default on).",
        },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DangerousStatement {
    #[serde(alias = "execSQL")]
    pub exec_sql: bool,
    #[serde(alias = "kernelCall")]
    pub kernel_call: bool,
    #[serde(alias = "systemCall")]
    pub system_call: bool,
    #[serde(alias = "insertReport")]
    pub insert_report: bool,
    #[serde(alias = "generateDynpro")]
    pub generate_dynpro: bool,
    #[serde(alias = "generateReport")]
    pub generate_report: bool,
    #[serde(alias = "generateSubroutine")]
    pub generate_subroutine: bool,
    #[serde(alias = "deleteReport")]
    pub delete_report: bool,
    #[serde(alias = "deleteTextpool")]
    pub delete_textpool: bool,
    #[serde(alias = "insertTextpool")]
    pub insert_textpool: bool,
    #[serde(alias = "deleteDynpro")]
    pub delete_dynpro: bool,
    #[serde(alias = "exportDynpro")]
    pub export_dynpro: bool,
    #[serde(alias = "editorCallForReport")]
    pub editor_call_for_report: bool,
    #[serde(alias = "dynamicSQL")]
    pub dynamic_sql: bool,
    #[serde(alias = "ignoreRAPQueryProvider")]
    pub ignore_rap_query_provider: bool,
}

impl Default for DangerousStatement {
    fn default() -> DangerousStatement {
        DangerousStatement {
            exec_sql: true,
            kernel_call: true,
            system_call: true,
            insert_report: true,
            generate_dynpro: true,
            generate_report: true,
            generate_subroutine: true,
            delete_report: true,
            delete_textpool: true,
            insert_textpool: true,
            delete_dynpro: true,
            export_dynpro: true,
            editor_call_for_report: true,
            dynamic_sql: true,
            ignore_rap_query_provider: true,
        }
    }
}

impl DangerousStatement {
    fn statement(&self, stmt: &Statement) -> Option<&'static str> {
        let (on, message) = match stmt.syntax().kind() {
            K::ExecSqlStmt => (self.exec_sql, "EXEC SQL"),
            K::CallKernelStmt => (self.kernel_call, "KERNEL CALL"),
            K::SystemCallStmt => (self.system_call, "SYSTEM-CALL"),
            K::InsertReportStmt => (self.insert_report, "INSERT REPORT"),
            K::GenerateDynproStmt => (self.generate_dynpro, "GENERATE DYNPRO"),
            K::GenerateReportStmt => (self.generate_report, "GENERATE REPORT"),
            K::GenerateSubroutinePoolStmt => (self.generate_subroutine, "GENERATE SUBROUTINE"),
            K::DeleteReportStmt => (self.delete_report, "DELETE REPORT"),
            K::DeleteTextpoolStmt => (self.delete_textpool, "DELETE TEXTPOOL"),
            K::InsertTextpoolStmt => (self.insert_textpool, "INSERT TEXTPOOL"),
            K::DeleteDynproStmt => (self.delete_dynpro, "DELETE DYNPRO"),
            K::ExportDynproStmt => (self.export_dynpro, "EXPORT DYNPRO"),
            K::EditorCallStmt => (
                self.editor_call_for_report
                    && stmt.tokens().iter().any(|t| t.text().eq_ignore_ascii_case("REPORT")),
                "EDITOR-CALL FOR REPORT",
            ),
            _ => return None,
        };
        on.then_some(message)
    }
}

/// abaplint's dynamic SQL: the first dynamic part of a database statement
/// that is not a literal.
fn is_dynamic_sql(stmt: &Statement) -> bool {
    let node = stmt.syntax();
    if !matches!(
        node.kind(),
        K::SelectStmt | K::UpdateDatabaseStmt | K::InsertDatabaseStmt | K::ModifyDatabaseStmt | K::DeleteDatabaseStmt
    ) && !is_plain_modify_from(node)
    {
        return false;
    }
    // abaplint's Dynamic also covers a parenthesized field list and a
    // parenthesized table name; only a literal inside counts as constant
    let Some(dynamic) = node.descendants().find(|n| match n.kind() {
        K::Dynamic => true,
        K::ParenExpr => n.parent().is_some_and(|p| p.kind() == K::SqlField),
        K::SqlSource => is_dynamic_source(n),
        _ => false,
    }) else {
        return false;
    };
    !dynamic.children_with_tokens().any(|e| {
            matches!(
                e.kind(),
                K::Literal | K::CharLiteral | K::StringLiteral | K::Number
            )
        })
}

impl Rule for DangerousStatement {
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
        let mut ignore_dynamic = false;
        for stmt in file.syntax().descendants().filter_map(Statement::cast) {
            match stmt.syntax().kind() {
                K::MethodStmt => {
                    let name: String = stmt
                        .tokens()
                        .iter()
                        .skip(1)
                        .take_while(|t| t.kind() != K::Period)
                        .map(|t| t.text().to_ascii_uppercase())
                        .collect();
                    ignore_dynamic = self.ignore_rap_query_provider && name == "IF_RAP_QUERY_PROVIDER~SELECT";
                }
                K::EndMethodStmt => ignore_dynamic = false,
                _ => {}
            }
            if let Some(message) = self.statement(&stmt) {
                cx.report(statement_span(&stmt), format!("Potential dangerous statement {message}"));
            }
            if self.dynamic_sql && !ignore_dynamic && is_dynamic_sql(&stmt) {
                cx.report(statement_span(&stmt), "Potential dangerous statement Dynamic SQL");
            }
        }
    }
}

declare_rule!(DangerousStatement);

/// `FROM (name)`: a table name in parentheses, not a parenthesized join.
fn is_dynamic_source(node: &kirigami_parser::abap::SyntaxNode) -> bool {
    node.first_child_or_token().is_some_and(|e| e.kind() == K::LParen)
        && node.children().count() == 1
        && node.children().all(|c| {
            c.kind() == K::SqlSource
                && c.children().count() == 1
                && c.children().all(|g| matches!(g.kind(), K::TypeName | K::PathExpr))
        })
}
