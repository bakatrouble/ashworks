//! `flex-config.xml` file model: serde shape, bool parsing, dump helpers.

use std::fmt::Write as _;

use super::{ConfigError, FlexConfig, Source, Tracked};
use serde::Deserialize;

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
pub(crate) fn attr_value(tag: &str, attr: &str) -> Option<String> {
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

pub(crate) fn parse_int(name: &str, raw: &str) -> Result<i64, ConfigError> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| ConfigError::Int(format!("{name} must be an integer, got '{}'", raw.trim())))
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
    pub(crate) benchmark: Option<String>,
    #[serde(rename = "benchmark-compiler-details", default)]
    pub(crate) benchmark_compiler_details: Option<String>,
    #[serde(default)]
    pub(crate) compiler: Option<CompilerXml>,
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct CompilerXml {
    #[serde(default)]
    pub(crate) accessible: Option<String>,
    #[serde(default)]
    pub(crate) strict: Option<String>,
    #[serde(rename = "allow-source-path-overlap", default)]
    pub(crate) allow_source_path_overlap: Option<String>,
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
    #[serde(default)]
    pub(crate) mobile: Option<String>,
    #[serde(rename = "show-actionscript-warnings", default)]
    pub(crate) show_actionscript_warnings: Option<String>,
    #[serde(rename = "show-binding-warnings", default)]
    pub(crate) show_binding_warnings: Option<String>,
    #[serde(rename = "show-deprecation-warnings", default)]
    pub(crate) show_deprecation_warnings: Option<String>,
    #[serde(rename = "keep-generated-actionscript", default)]
    pub(crate) keep_generated_actionscript: Option<String>,
    // `<locale>` is intentionally not modelled here: repeated
    // elements are duplicate-field errors for serde, while the
    // reference folds every occurrence (`scan_locale_occurrences`).
    #[serde(rename = "library-path", default)]
    pub(crate) library_path: Option<ListXml>,
}

/// A list wrapper accepting either repeated `<path-element>`/`<locale-element>`
/// children (SDK style) or bare repeated text.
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

impl FlexConfig {
    /// Top-level (non-`compiler`) scalar elements of one file layer:
    /// `target-player`, `swf-version`, `benchmark`,
    /// `benchmark-compiler-details` (Java `Configuration` vars).
    pub(crate) fn apply_file_top_level(&mut self, parsed: &FileConfig) -> Result<(), ConfigError> {
        if let Some(v) = &parsed.target_player {
            self.target_player = Tracked::new(v.trim().to_string(), Source::File);
        }
        if let Some(v) = &parsed.swf_version {
            self.swf_version = Tracked::new(v.trim().to_string(), Source::File);
        }
        // `<benchmark>` bool (missing/wrong shape errors like the
        // `compiler.*` bools).
        if let Some(v) = parsed.benchmark.as_deref() {
            self.benchmark = Tracked::new(parse_bool("benchmark", v)?, Source::File);
        }
        if let Some(v) = &parsed.benchmark_compiler_details {
            let details = parse_int("benchmark-compiler-details", v)?;
            self.benchmark_compiler_details = Tracked::new(details, Source::File);
        }
        Ok(())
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
/// Dump impl (see `FlexConfig::dump_xml`): the reference
/// `FileConfigurator.formatBuffer` shape over the full registered
/// variable table ([`super::dump_template`]), with the tracked values
/// this port models substituted in. Unmodeled variables keep their
/// template (SDK-default) rendering.
pub(crate) fn dump_xml(config: &FlexConfig) -> String {
    let c = &config.compiler;
    let mut out = String::from(super::dump_template::DUMP_TEMPLATE);
    replace_value(&mut out, "target-player", &config.target_player.value);
    replace_value(&mut out, "swf-version", &config.swf_version.value);
    if let Some(output) = &config.output {
        replace_value(&mut out, "output", &output.value);
    } else {
        collapse_output_usage(&mut out);
    }
    for (name, tracked) in [
        ("accessible", &c.accessible),
        ("as3", &c.as3),
        ("debug", &c.debug),
        ("es", &c.es),
        (
            "keep-generated-actionscript",
            &c.keep_generated_actionscript,
        ),
        ("omit-trace-statements", &c.omit_trace_statements),
        ("optimize", &c.optimize),
        ("show-actionscript-warnings", &c.show_actionscript_warnings),
        ("show-binding-warnings", &c.show_binding_warnings),
        ("strict", &c.strict),
        ("allow-source-path-overlap", &c.allow_source_path_overlap),
        ("mobile", &c.mobile),
    ] {
        replace_value(&mut out, name, &tracked.value.to_string());
    }
    switch_bool(
        &mut out,
        "advanced-telemetry",
        "compiler.advanced-telemetry",
        6,
        &c.advanced_telemetry,
    );
    switch_bool(&mut out, "warnings", "warnings", 3, &c.warnings);
    switch_bool(&mut out, "benchmark", "benchmark", 3, &config.benchmark);
    replace_list(&mut out, "locale", "locale-element", &c.locale.value);
    replace_list(
        &mut out,
        "library-path",
        "path-element",
        &c.library_path.value,
    );
    replace_keep_as3_metadata(&mut out, &c.keep_as3_metadata.value);
    out
}

/// Replace the text content of the first single-line `<name>…</name>`
/// element (the template's rendered-value form for scalar variables).
fn replace_value(out: &mut String, name: &str, value: &str) {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let Some(open_at) = out.find(&open) else {
        return;
    };
    let inner_start = open_at + open.len();
    let Some(close_rel) = out[inner_start..].find(&close) else {
        return;
    };
    let inner_end = inner_start + close_rel;
    if out[inner_start..inner_end].contains('<') {
        return;
    }
    out.replace_range(inner_start..inner_end, value);
}

/// Bool variables whose template form is the usage comment (null in
/// the SDK config): a file/CLI-set value renders the element form
/// instead (Java `formatBuffer` values-present branch).
fn switch_bool(
    out: &mut String,
    name: &str,
    fullname: &str,
    indent: usize,
    tracked: &Tracked<bool>,
) {
    if tracked.source == Source::Defaults {
        return;
    }
    let Some(block) = usage_block_range(out, fullname) else {
        return;
    };
    let pad = " ".repeat(indent);
    out.replace_range(block, &format!("{pad}<{name}>{}</{name}>\n", tracked.value));
}

/// Byte range of a `<!-- {fullname} usage: … -->` block (line start
/// through the closing `-->\n`).
fn usage_block_range(out: &str, fullname: &str) -> Option<std::ops::Range<usize>> {
    let at = out.find(&format!("<!-- {fullname} usage:"))?;
    let start = out[..at].rfind('\n').map_or(0, |nl| nl + 1);
    let end = at + out[at..].find("-->\n")? + 4;
    Some(start..end)
}

/// Unset `output` renders the usage form (the template was captured
/// with `-output=output.swf` set).
fn collapse_output_usage(out: &mut String) {
    let Some(open_at) = out.find("<output>") else {
        return;
    };
    let Some(close_rel) = out[open_at..].find("</output>\n") else {
        return;
    };
    let end = open_at + close_rel + "</output>\n".len();
    out.replace_range(
        open_at..end,
        "<!-- output usage:\n   <output>filename</output>\n   -->\n",
    );
}

/// List variables (`locale`, `library-path`) under `<compiler>`: values
/// render one child element each; an empty list renders the usage form
/// (probed for `--locale=`).
fn replace_list(out: &mut String, wrapper: &str, child: &str, values: &[String]) {
    let open = format!("      <{wrapper}>\n");
    let close = format!("      </{wrapper}>\n");
    let (Some(open_at), Some(close_at)) = (out.find(&open), out.find(&close)) else {
        return;
    };
    if values.is_empty() {
        let usage = format!(
            "      <!-- compiler.{wrapper} usage:\n      <{wrapper}>\n         <{child}>string</{child}>\n         <{child}>string</{child}>\n      </{wrapper}>\n      -->\n"
        );
        out.replace_range(open_at..close_at + close.len(), &usage);
        return;
    }
    let mut inner = String::new();
    for value in values {
        let _ = writeln!(inner, "         <{child}>{value}</{child}>");
    }
    out.replace_range(open_at + open.len()..close_at, &inner);
}

/// `compiler.keep-as3-metadata` names (template renders the usage
/// form; set values render one `<name>` child per name).
fn replace_keep_as3_metadata(out: &mut String, values: &[String]) {
    if values.is_empty() {
        return;
    }
    let Some(block) = usage_block_range(out, "compiler.keep-as3-metadata") else {
        return;
    };
    let mut rendered = String::from("      <keep-as3-metadata>\n");
    for value in values {
        let _ = writeln!(rendered, "         <name>{value}</name>");
    }
    rendered.push_str("      </keep-as3-metadata>\n");
    out.replace_range(block, &rendered);
}
