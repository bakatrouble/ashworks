//! `flex-config.xml` file model: serde shape, bool parsing, dump helpers.

use super::{ConfigError, Source, Tracked};
use serde::Deserialize;

pub(crate) fn dump_bool(name: &str, tracked: &Tracked<bool>, comment: &str) -> String {
    format!(
        "      <!-- {}: {} -->\n      <{name}>{}</{name}>\n",
        tracked.source, comment, tracked.value
    )
}

pub(crate) fn parse_bool(name: &str, raw: &str) -> Result<bool, ConfigError> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(ConfigError::Bool(format!(
            "{name} must be 'true' or 'false', got '{other}'"
        ))),
    }
}

// `flex-config.xml` file model (serde shape for the covered subset).
//
// Serde structs ignore unknown elements by default, which is how the spike
// tolerates full-size SDK config files while only modeling a few fields.
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(rename = "flex-config")]
pub(crate) struct FileConfig {
    #[serde(rename = "target-player", default)]
    pub(crate) target_player: Option<String>,
    #[serde(rename = "swf-version", default)]
    pub(crate) swf_version: Option<String>,
    #[serde(default)]
    pub(crate) compiler: Option<CompilerXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct CompilerXml {
    #[serde(default)]
    pub(crate) accessible: Option<String>,
    #[serde(default)]
    pub(crate) strict: Option<String>,
    #[serde(default)]
    pub(crate) as3: Option<String>,
    #[serde(default)]
    pub(crate) es: Option<String>,
    #[serde(default)]
    pub(crate) optimize: Option<String>,
    #[serde(rename = "omit-trace-statements", default)]
    pub(crate) omit_trace_statements: Option<String>,
    #[serde(default)]
    pub(crate) debug: Option<String>,
    #[serde(rename = "show-actionscript-warnings", default)]
    pub(crate) show_actionscript_warnings: Option<String>,
    #[serde(rename = "keep-generated-actionscript", default)]
    pub(crate) keep_generated_actionscript: Option<String>,
    #[serde(default)]
    pub(crate) locale: Option<ListXml>,
    #[serde(rename = "library-path", default)]
    pub(crate) library_path: Option<ListXml>,
}

/// A list wrapper accepting either repeated `<path-element>`/`<locale-element>`
/// children (SDK style) or bare repeated text (kept for fixture brevity).
#[derive(Debug, Deserialize, Default)]
pub(crate) struct ListXml {
    #[serde(rename = "path-element", default)]
    pub(crate) path_elements: Vec<String>,
    #[serde(rename = "locale-element", default)]
    pub(crate) locale_elements: Vec<String>,
    #[serde(rename = "$text", default)]
    pub(crate) text: Option<String>,
}

impl ListXml {
    pub(crate) fn file_elements(self) -> Vec<String> {
        self.elements()
    }

    fn elements(self) -> Vec<String> {
        let mut out: Vec<String> = self
            .path_elements
            .into_iter()
            .chain(self.locale_elements)
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
        if out.is_empty() {
            if let Some(text) = self.text {
                let text = text.trim().to_string();
                if !text.is_empty() {
                    out.push(text);
                }
            }
        }
        out
    }
}

impl std::fmt::Display for super::Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Defaults => write!(f, "defaults"),
            Source::File => write!(f, "file"),
            Source::Cli => write!(f, "command line"),
        }
    }
}

impl std::fmt::Display for super::ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            super::ConfigError::Io(msg) => write!(f, "configuration I/O error: {msg}"),
            super::ConfigError::Xml(msg) => write!(f, "configuration parse error: {msg}"),
            super::ConfigError::Bool(msg) => write!(f, "configuration value error: {msg}"),
        }
    }
}

impl std::error::Error for super::ConfigError {}
