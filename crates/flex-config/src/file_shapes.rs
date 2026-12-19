//! Serde sub-shapes for the FLEX-316 slice-2 file sections
//! (composite wrappers: pairs, frames, licenses, metadata,
//! RSL paths, fonts/mxml/namespaces). Split from
//! `file_sections` for the layout cap.

use serde::Deserialize;

use super::file::parse_bool;
use super::file_model::ListXml;
use super::{ConfigError, Source, TokenContext, Tracked, expand_tokens};

#[derive(Debug, Deserialize, Default)]
pub(crate) struct PairXml {
    #[serde(default)]
    pub width: Option<String>,
    #[serde(default)]
    pub height: Option<String>,
    #[serde(rename = "max-recursion-depth", default)]
    pub max_recursion_depth: Option<String>,
    #[serde(rename = "max-execution-time", default)]
    pub max_execution_time: Option<String>,
}

impl PairXml {
    pub(crate) fn values(&self) -> Vec<String> {
        [
            self.width.as_deref(),
            self.height.as_deref(),
            self.max_recursion_depth.as_deref(),
            self.max_execution_time.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
    }
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct FrameXml {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub classname: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "frames")]
pub(crate) struct FramesXml {
    #[serde(default)]
    pub frame: Vec<FrameXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct LicenseXml {
    #[serde(default)]
    pub product: Option<String>,
    #[serde(rename = "serial-number", default)]
    pub serial_number: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "licenses")]
pub(crate) struct LicensesXml {
    #[serde(default)]
    pub license: Vec<LicenseXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct LocalizedXml {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub lang: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct MetadataXml {
    #[serde(default)]
    pub contributor: Vec<String>,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub language: Vec<String>,
    #[serde(rename = "localized-description", default)]
    pub localized_description: Vec<LocalizedXml>,
    #[serde(rename = "localized-title", default)]
    pub localized_title: Vec<LocalizedXml>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct RslPathXml {
    #[serde(rename = "path-element", default)]
    pub path_elements: Vec<String>,
    #[serde(rename = "rsl-url", default)]
    pub rsl_urls: Vec<String>,
    #[serde(rename = "policy-file-url", default)]
    pub policy_file_urls: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct AppDomainXml {
    #[serde(rename = "path-element", default)]
    pub path_elements: Vec<String>,
    #[serde(rename = "application-domain-target", default)]
    pub targets: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "runtime-shared-library-settings")]
pub(crate) struct RslSettingsXml {
    #[serde(rename = "application-domain", default)]
    pub application_domain: Vec<AppDomainXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct LangRangeXml {
    #[serde(default)]
    pub lang: Vec<String>,
    #[serde(default)]
    pub range: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct LanguagesXml {
    #[serde(rename = "language-range", default)]
    pub language_range: Option<LangRangeXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct FontsXml {
    #[serde(rename = "flash-type", default)]
    pub flash_type: Option<String>,
    #[serde(default)]
    pub languages: Option<LanguagesXml>,
    #[serde(rename = "local-font-paths", default)]
    pub local_font_paths: Option<ListXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct MxmlXml {
    #[serde(rename = "compatibility-version", default)]
    pub compatibility_version: Option<String>,
    #[serde(rename = "minimum-supported-version", default)]
    pub minimum_supported_version: Option<String>,
    #[serde(rename = "qualified-type-selectors", default)]
    pub qualified_type_selectors: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct NamespaceXml {
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default)]
    pub manifest: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "namespaces")]
pub(crate) struct NamespacesXml {
    #[serde(default)]
    pub namespace: Vec<NamespaceXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct DefineXml {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub value: Vec<String>,
}

pub(crate) fn joined(parts: &[Option<String>]) -> Option<String> {
    let texts: Vec<String> = parts
        .iter()
        .flatten()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect();
    (!texts.is_empty()).then(|| texts.join(","))
}

pub(crate) fn joined_lists(lists: &[&[String]]) -> Option<String> {
    let texts: Vec<String> = lists
        .iter()
        .flat_map(|list| list.iter())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect();
    (!texts.is_empty()).then(|| texts.join(","))
}

pub(crate) fn texts(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

pub(crate) fn apply_bool(
    slot: &mut Tracked<bool>,
    value: Option<&str>,
    name: &str,
) -> Result<(), ConfigError> {
    if let Some(v) = value {
        *slot = Tracked::new(parse_bool(name, v)?, Source::File);
    }
    Ok(())
}

pub(crate) fn apply_string(slot: &mut Option<Tracked<String>>, value: Option<&str>) {
    if let Some(v) = value {
        *slot = Some(Tracked::new(v.trim().to_string(), Source::File));
    }
}

pub(crate) fn apply_list(
    slot: &mut Tracked<Vec<String>>,
    xml: Option<ListXml>,
    tokens: &TokenContext,
) {
    if let Some(list) = xml {
        let values = list
            .file_elements()
            .into_iter()
            .map(|e| expand_tokens(&e, tokens))
            .collect();
        *slot = Tracked::new(values, Source::File);
    }
}

pub(crate) fn apply_texts(slot: &mut Tracked<Vec<String>>, values: Vec<String>) {
    if !values.is_empty() {
        *slot = Tracked::new(texts(values), Source::File);
    }
}
