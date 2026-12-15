//! `cds_naming`: prefixes of CDS entity names after the VDM rules.

use crate::{Context, Group, Interests, Meta, OptionDoc, Rule, Source, Tag, declare_rule};
use abap_syntax::{Severity, Span};
use abap_syntax::cds::Dialect;
use kirigami_parser::cds::SyntaxKind as K;
use serde::{Deserialize, Serialize};

static META: Meta = Meta {
    id: "cds_naming",
    title: "CDS Naming",
    group: Group::Naming,
    tags: &[Tag::SingleFile],
    severity: Severity::Warning,
    description: "Checks CDS naming conventions based on the VDM prefix rules: I_ for interface views, \
                  C_ for consumption views, R_ for restricted reuse views, P_ for private views, A_ for \
                  remote API views, X_ for view extends, E_ for extension include views, F_ for derivation \
                  functions, D_ for abstract entities; with Z for the custom namespace.",
    bad_example: "define view entity ZMY_VIEW as select from source { key id }",
    good_example: "define view entity ZI_MY_VIEW as select from source { key id }",
    pragma: None,
    pseudo_comment: None,
    options: &[
        OptionDoc { name: "basic_interface_view", description: "Prefix for basic interface views (default `ZI_`)." },
        OptionDoc { name: "composite_interface_view", description: "Prefix for composite interface views (default `ZI_`)." },
        OptionDoc { name: "consumption_view", description: "Prefix for consumption views (default `ZC_`)." },
        OptionDoc { name: "basic_restricted_reuse_view", description: "Prefix for basic restricted reuse views (default `ZR_`)." },
        OptionDoc { name: "composite_restricted_reuse_view", description: "Prefix for composite restricted reuse views (default `ZR_`)." },
        OptionDoc { name: "private_view", description: "Prefix for private views (default `ZP_`)." },
        OptionDoc { name: "remote_api_view", description: "Prefix for remote API views (default `ZA_`)." },
        OptionDoc { name: "view_extend", description: "Prefix for view extends (default `ZX_`)." },
        OptionDoc { name: "extension_include_view", description: "Prefix for extension include views (default `ZE_`)." },
        OptionDoc { name: "derivation_function", description: "Prefix for derivation functions (default `ZF_`)." },
        OptionDoc { name: "abstract_entity", description: "Prefix for abstract entities (default `ZD_`)." },
    ],
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CdsNaming {
    #[serde(alias = "basicInterfaceView")]
    pub basic_interface_view: String,
    #[serde(alias = "compositeInterfaceView")]
    pub composite_interface_view: String,
    #[serde(alias = "consumptionView")]
    pub consumption_view: String,
    #[serde(alias = "basicRestrictedReuseView")]
    pub basic_restricted_reuse_view: String,
    #[serde(alias = "compositeRestrictedReuseView")]
    pub composite_restricted_reuse_view: String,
    #[serde(alias = "privateView")]
    pub private_view: String,
    #[serde(alias = "remoteAPIView")]
    pub remote_api_view: String,
    #[serde(alias = "viewExtend")]
    pub view_extend: String,
    #[serde(alias = "extensionIncludeView")]
    pub extension_include_view: String,
    #[serde(alias = "derivationFunction")]
    pub derivation_function: String,
    #[serde(alias = "abstractEntity")]
    pub abstract_entity: String,
}

impl Default for CdsNaming {
    fn default() -> CdsNaming {
        CdsNaming {
            basic_interface_view: "ZI_".into(),
            composite_interface_view: "ZI_".into(),
            consumption_view: "ZC_".into(),
            basic_restricted_reuse_view: "ZR_".into(),
            composite_restricted_reuse_view: "ZR_".into(),
            private_view: "ZP_".into(),
            remote_api_view: "ZA_".into(),
            view_extend: "ZX_".into(),
            extension_include_view: "ZE_".into(),
            derivation_function: "ZF_".into(),
            abstract_entity: "ZD_".into(),
        }
    }
}

impl CdsNaming {
    fn prefixes(&self, kind: K) -> Vec<&str> {
        match kind {
            K::ExtendDef => vec![&self.view_extend],
            K::AbstractEntityDef => vec![&self.abstract_entity],
            K::TableFunctionDef => vec![&self.derivation_function],
            K::ViewEntityDef | K::ViewDef | K::CustomEntityDef => vec![
                &self.basic_interface_view,
                &self.composite_interface_view,
                &self.consumption_view,
                &self.basic_restricted_reuse_view,
                &self.composite_restricted_reuse_view,
                &self.private_view,
                &self.remote_api_view,
                &self.extension_include_view,
            ],
            _ => Vec::new(),
        }
    }
}

impl Rule for CdsNaming {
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
        let Source::Cds(parse, Dialect::Ddls) = cx.file.source else { return };
        if !parse.errors().is_empty() {
            return;
        }
        let Some(def) = parse.source_file().definitions().next() else { return };
        let prefixes = self.prefixes(def.kind());
        if prefixes.is_empty() {
            return;
        }
        let Some(name) = def.name() else { return };
        let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        let upper = name.to_ascii_uppercase();
        if prefixes.iter().any(|p| upper.starts_with(&p.to_ascii_uppercase())) {
            return;
        }
        let mut unique: Vec<&str> = Vec::new();
        for p in prefixes {
            if !unique.contains(&p) {
                unique.push(p);
            }
        }
        let message = format!(
            "CDS name \"{name}\" should have one of the expected prefixes: {}",
            unique.join(", ")
        );
        let end = cx.file.lines.line_range(0).end as u32;
        cx.report(Span::new(0, end), message);
    }
}

declare_rule!(CdsNaming);
