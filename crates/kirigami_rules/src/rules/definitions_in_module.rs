//! `definitions_in_module`: declarations inside `MODULE … ENDMODULE`.

use crate::util::statement_span;
use crate::{Context, Group, Interests, Meta, Rule, Tag, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile, Statement};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "definitions_in_module",
    title: "Definitions inside MODULE",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports `DATA`, `TYPES` and `CONSTANTS` inside `MODULE … ENDMODULE`: they \
                  belong to the global program, not to the module.",
    bad_example: "MODULE init_2000 OUTPUT.\n  DATA: lt_field_cat TYPE lvc_t_fcat.\nENDMODULE.",
    good_example: "DATA: lt_field_cat TYPE lvc_t_fcat.\nMODULE init_2000 OUTPUT.\n  WRITE 'hello'.\nENDMODULE.",
    pragma: None,
    pseudo_comment: None,
    options: &[],
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DefinitionsInModule {}

/// `DATA x`, `TYPES x` and `CONSTANTS x`, not `BEGIN OF` or `END OF`.
fn is_definition(stmt: &Statement) -> bool {
    if !matches!(stmt.kind(), K::DataStmt | K::TypesStmt | K::ConstantsStmt) {
        return false;
    }
    let tokens = stmt.tokens();
    !(tokens.len() > 2
        && matches!(tokens[1].text().to_ascii_uppercase().as_str(), "BEGIN" | "END")
        && tokens[2].text().eq_ignore_ascii_case("OF"))
}

impl Rule for DefinitionsInModule {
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
        let spans: Vec<_> = file
            .syntax()
            .descendants()
            .filter(|n| n.kind() == K::ModuleBlock)
            .flat_map(|m| m.descendants().filter(|n| n.kind().is_statement()).filter_map(Statement::cast))
            .filter(is_definition)
            .map(|s| statement_span(&s))
            .collect();
        for span in spans {
            cx.report(span, "Definitions inside MODULE are global, move them outside the module");
        }
    }
}

declare_rule!(DefinitionsInModule);
