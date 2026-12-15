//! `function_module_recommendations`: function modules with a better
//! replacement.

use crate::util::{has_syntax_errors, token_span};
use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Tag, Version, declare_rule};
use abap_syntax::Severity;
use kirigami_parser::abap::SyntaxKind as K;
use kirigami_parser::abap::ast::{AstNode, SourceFile};
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "function_module_recommendations",
    title: "Function Module Recommendations",
    group: Group::Other,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Reports calls of function modules that have a better replacement, such as \
                  `GUID_CREATE` (use `CL_SYSTEM_UUID`). Only names given as literals are checked.",
    bad_example: "CALL FUNCTION 'GUID_CREATE'\n  IMPORTING\n    ev_guid_32 = guid.",
    good_example: "guid = cl_system_uuid=>create_uuid_c32_static( ).",
    pragma: None,
    pseudo_comment: None,
    options: &[OptionDoc {
        name: "recommendations",
        description: "The function modules (`name`), their replacement (`replace`) and \
                      optionally the version from which the recommendation holds (`from`).",
    }],
};

/// A function module and its replacement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recommendation {
    pub name: String,
    pub replace: String,
    /// The version from which the recommendation holds, such as `v757`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FunctionModuleRecommendations {
    pub recommendations: Vec<Recommendation>,
}

const DEFAULTS: &[(&str, &str)] = &[
        ("CALCULATE_HASH_FOR_CHAR", "use CL_ABAP_MESSAGE_DIGEST"),
        ("CALCULATE_HASH_FOR_RAW", "use CL_ABAP_HMAC or CL_ABAP_MESSAGE_DIGEST"),
        ("CCU_TIMESTAMP_DIFFERENCE", "use CL_ABAP_TSTMP"),
        ("CLPB_EXPORT", "use CL_GUI_FRONTEND_SERVICES"),
        ("CLPB_IMPORT", "use CL_GUI_FRONTEND_SERVICES"),
        ("CONVERT_DATE_TO_EXTERNAL", "use CL_ABAP_DATFM"),
        ("CONVERT_TIME_INPUT", "use CL_ABAP_TIMEFM"),
        ("DOWNLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("ECATT_CONV_XSTRING_TO_STRING", "use CL_BINARY_CONVERT"),
        ("F4_FILENAME", "use CL_GUI_FRONTEND_SERVICES"),
        ("FUNCTION_EXISTS", "surround with try-catch CX_SY_DYN_CALL_ILLEGAL_METHOD instead"),
        ("GUI_CREATE_DIRECTORY", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_DELETE_FILE", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_DOWNLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_EXEC", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_FB_USAGE", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_FILE_LOAD_DIALOG", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_FILE_SAVE_DIALOG", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_GET_DESKTOP_INFO", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_GET_FILE_INFO", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_GET_REGVALUE", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_MULTIPLE_FILE_LOAD_DIALOG", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_REMOVE_DIRECTORY", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_RUN", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_SET_REGVALUE", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_UPLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_VSS_DOWNLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUI_VSS_UPLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("GUID_CREATE", "use CL_SYSTEM_UUID"),
        ("IGN_TIMESTAMP_DIFFERENCE", "use CL_ABAP_TSTMP"),
        ("IGN_TIMESTAMP_PLUSMINUS", "use CL_ABAP_TSTMP"),
        ("ISM_SD_GET_PRICING_CONDITIONS", "use CL_PRC_RESULT_FACTORY as per note 2220005"),
        ("JOB_CREATE", "use CL_BP_ABAP_JOB"),
        ("JOB_SUBMIT", "use CL_BP_ABAP_JOB"),
        ("MD5_CALCULATE_HASH_FOR_CHAR", "use CL_ABAP_MESSAGE_DIGEST"),
        ("MD5_CALCULATE_HASH_FOR_RAW", "use CL_ABAP_MESSAGE_DIGEST"),
        ("POPUP_TO_CONFIRM_LOSS_OF_DATA", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_CONFIRM_STEP", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_CONFIRM_WITH_MESSAGE", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_CONFIRM_WITH_VALUE", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_CONFIRM_WITH_VALUE_2", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_DECIDE", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_DECIDE_INFO", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_DECIDE_WITH_MESSAGE", "use POPUP_TO_CONFIRM"),
        ("POPUP_TO_GET_VALUE", "use POPUP_GET_VALUES"),
        ("QF05_RANDOM_INTEGER", "use CL_ABAP_RANDOM_INT"),
        ("REGISTRY_GET", "use CL_GUI_FRONTEND_SERVICES"),
        ("REGISTRY_SET", "use CL_GUI_FRONTEND_SERVICES"),
        ("REUSE_ALV_GRID_DISPLAY", "use CL_SALV_TABLE=>FACTORY or CL_GUI_ALV_GRID"),
        ("ROUND", "use built in function: round()"),
        ("SAPGUI_PROGRESS_INDICATOR", "use CL_PROGRESS_INDICATOR"),
        ("SCMS_BASE64_DECODE_STR", "use class CL_HTTP_UTILITY methods"),
        ("SCMS_STRING_TO_XSTRING", "use CL_BINARY_CONVERT"),
        ("SO_NEW_DOCUMENT_ATT_SEND_API1", "use CL_BCS"),
        ("SSFC_BASE64_DECODE", "use class CL_HTTP_UTILITY methods"),
        ("SSFC_BASE64_ENCODE", "use class CL_HTTP_UTILITY methods"),
        ("SUBST_GET_FILE_LIST", "see note 1686357"),
        ("SYSTEM_GET_UNIQUE_ID", "use CL_SYSTEM_UUID"),
        ("SYSTEM_UUID_C_CREATE", "use CL_SYSTEM_UUID"),
        ("UPLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_DOWNLOAD", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_EXECUTE", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_FILENAME_GET", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_FILE_ATTRIB", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_FILE_COPY", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_FILE_DELETE", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_QUERY", "use CL_GUI_FRONTEND_SERVICES"),
        ("WS_UPLOAD", "use CL_GUI_FRONTEND_SERVICES"),
];

impl Default for FunctionModuleRecommendations {
    fn default() -> FunctionModuleRecommendations {
        FunctionModuleRecommendations {
            recommendations: DEFAULTS
                .iter()
                .map(|(name, replace)| Recommendation {
                    name: name.to_string(),
                    replace: replace.to_string(),
                    from: None,
                })
                .collect(),
        }
    }
}

impl Rule for FunctionModuleRecommendations {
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
        if self.recommendations.is_empty() || has_syntax_errors(cx) {
            return;
        }
        let version = cx.settings.version;
        let mut out = Vec::new();
        for stmt in file.statements().filter(|s| s.kind() == K::CallFunctionStmt) {
            let Some(token) = stmt
                .syntax()
                .children()
                .next()
                .filter(|n| n.kind() == K::Literal)
                .and_then(|l| l.first_token())
                .filter(|t| t.kind() == K::CharLiteral)
            else {
                continue;
            };
            let text = token.text();
            let name = text[1..text.len().saturating_sub(1).max(1)].to_ascii_uppercase();
            let found = self.recommendations.iter().find(|r| {
                r.name.eq_ignore_ascii_case(&name)
                    && r.from.as_deref().is_none_or(|f| f.parse::<Version>().is_ok_and(|f| version >= f))
            });
            if let Some(r) = found {
                out.push((
                    token_span(&token),
                    format!("Recommendation: Replace Function {} with: {}", r.name, r.replace),
                ));
            }
        }
        for (span, message) in out {
            cx.report(span, message);
        }
    }
}

declare_rule!(FunctionModuleRecommendations);
