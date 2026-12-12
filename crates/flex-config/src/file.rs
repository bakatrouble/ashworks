//! `flex-config.xml` file model: serde shape, bool parsing, dump helpers.

use std::fmt::Write as _;

use super::{CompilerSection, ConfigError, FlexConfig, Source, TokenContext, Tracked};
use serde::Deserialize;

pub(crate) fn dump_bool(name: &str, tracked: &Tracked<bool>, comment: &str) -> String {
    format!(
        "      <!-- {}: {} -->\n      <{name}>{}</{name}>\n",
        tracked.source, comment, tracked.value
    )
}

/// Names from every `<keep-as3-metadata>` block in a config document
/// (`<metadata name="…"/>` children; `cfgKeepAs3Metadata` unions
/// them). Hand-scanned: the serde model above does not collect
/// repeated attribute-only elements, and unknown elements are
/// otherwise ignored by design. Attribute values are taken verbatim
/// (metadata names are identifiers, no entities to decode).
#[must_use]
pub(crate) fn scan_keep_as3_names(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find("<keep-as3-metadata") {
        let after_open = &rest[open..];
        let Some(block_end) = after_open.find("</keep-as3-metadata>") else {
            break;
        };
        let block = &after_open[..block_end];
        let mut inner = block;
        while let Some(tag) = inner.find("<metadata") {
            let tag = &inner[tag..];
            let Some(tag_end) = tag.find('>') else { break };
            let tag = &tag[..tag_end];
            if let Some(name) = attr_value(tag, "name") {
                names.push(name);
            }
            inner = &inner[tag.len()..];
        }
        rest = &after_open[block_end..];
    }
    names
}

/// First `name="…"` / `name='…'` attribute value in one tag's text.
fn attr_value(tag: &str, attr: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i + attr.len() < bytes.len() {
        if &tag[i..i + attr.len()] == attr && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            let mut j = i + attr.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) == Some(&b'=') {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if let Some(&quote) = bytes.get(j)
                    && (quote == b'"' || quote == b'\'')
                {
                    let start = j + 1;
                    if let Some(end) = tag[start..].find(quote as char) {
                        return Some(tag[start..start + end].to_string());
                    }
                }
            }
        }
        i += 1;
    }
    None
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
    #[serde(rename = "advanced-telemetry", default)]
    pub(crate) advanced_telemetry: Option<String>,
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
        if out.is_empty()
            && let Some(text) = self.text
        {
            let text = text.trim().to_string();
            if !text.is_empty() {
                out.push(text);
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
/// Dump impl (see `FlexConfig::dump_xml`).
pub(crate) fn dump_xml(config: &FlexConfig) -> String {
    let c = &config.compiler;
    let mut out = String::from("<?xml version=\"1.0\"?>\n<flex-config>\n");
    let _ = write!(
        out,
        "   <!-- {} -->\n   <target-player>{}</target-player>\n",
        config.target_player.source, config.target_player.value
    );
    let _ = write!(
        out,
        "   <!-- {} -->\n   <swf-version>{}</swf-version>\n",
        config.swf_version.source, config.swf_version.value
    );
    if let Some(output) = &config.output {
        let _ = write!(
            out,
            "   <!-- {} -->\n   <output>{}</output>\n",
            output.source, output.value
        );
    }
    out.push_str("   <compiler>\n");
    for (name, value, comment) in [
        (
            "accessible",
            &c.accessible,
            "Turn on generation of accessible SWFs.",
        ),
        (
            "advanced-telemetry",
            &c.advanced_telemetry,
            "Turn on advanced telemetry.",
        ),
        (
            "strict",
            &c.strict,
            "Run the AS3 compiler in strict error checking mode.",
        ),
        (
            "as3",
            &c.as3,
            "Use the ActionScript 3 class based object model.",
        ),
        (
            "es",
            &c.es,
            "Use the ECMAScript edition 3 prototype based object model.",
        ),
        (
            "optimize",
            &c.optimize,
            "Enable post-link SWF optimization.",
        ),
        (
            "omit-trace-statements",
            &c.omit_trace_statements,
            "Enable trace statement omission.",
        ),
        ("debug", &c.debug, "Turn on generation of debuggable SWFs."),
        (
            "show-actionscript-warnings",
            &c.show_actionscript_warnings,
            "Detect legal but potentially incorrect code.",
        ),
        (
            "keep-generated-actionscript",
            &c.keep_generated_actionscript,
            "Save the generated ActionScript source files.",
        ),
    ] {
        out.push_str(&dump_bool(name, value, comment));
    }
    let _ = write!(out, "      <!-- {} -->\n      <locale>\n", c.locale.source);
    for element in &c.locale.value {
        let _ = writeln!(out, "         <locale-element>{element}</locale-element>");
    }
    out.push_str("      </locale>\n");
    let _ = write!(
        out,
        "      <!-- {} -->\n      <library-path>\n",
        c.library_path.source
    );
    for element in &c.library_path.value {
        let _ = writeln!(out, "         <path-element>{element}</path-element>");
    }
    out.push_str("      </library-path>\n");
    out.push_str("   </compiler>\n</flex-config>\n");
    out
}
/// `<compiler>` section layer (see `FlexConfig::apply_file`).
pub(crate) fn apply_compiler(
    c: &mut CompilerSection,
    compiler: CompilerXml,
    tokens: &TokenContext,
) -> Result<(), ConfigError> {
    if let Some(v) = compiler.accessible {
        c.accessible = Tracked::new(parse_bool("compiler.accessible", &v)?, Source::File);
    }
    if let Some(v) = compiler.strict {
        c.strict = Tracked::new(parse_bool("compiler.strict", &v)?, Source::File);
    }
    if let Some(v) = compiler.as3 {
        c.as3 = Tracked::new(parse_bool("compiler.as3", &v)?, Source::File);
    }
    if let Some(v) = compiler.es {
        c.es = Tracked::new(parse_bool("compiler.es", &v)?, Source::File);
    }
    if let Some(v) = compiler.optimize {
        c.optimize = Tracked::new(parse_bool("compiler.optimize", &v)?, Source::File);
    }
    if let Some(v) = compiler.omit_trace_statements {
        c.omit_trace_statements = Tracked::new(
            parse_bool("compiler.omit-trace-statements", &v)?,
            Source::File,
        );
    }
    if let Some(v) = compiler.debug {
        c.debug = Tracked::new(parse_bool("compiler.debug", &v)?, Source::File);
    }
    if let Some(v) = compiler.advanced_telemetry {
        c.advanced_telemetry =
            Tracked::new(parse_bool("compiler.advanced-telemetry", &v)?, Source::File);
    }
    if let Some(v) = compiler.show_actionscript_warnings {
        c.show_actionscript_warnings = Tracked::new(
            parse_bool("compiler.show-actionscript-warnings", &v)?,
            Source::File,
        );
    }
    if let Some(v) = compiler.keep_generated_actionscript {
        c.keep_generated_actionscript = Tracked::new(
            parse_bool("compiler.keep-generated-actionscript", &v)?,
            Source::File,
        );
    }
    if let Some(locale) = compiler.locale {
        c.locale = Tracked::new(locale.file_elements(), Source::File);
    }
    if let Some(library_path) = compiler.library_path {
        c.library_path = Tracked::new(
            library_path
                .file_elements()
                .into_iter()
                .map(|e| super::expand_tokens(&e, tokens))
                .collect(),
            Source::File,
        );
    }
    Ok(())
}
