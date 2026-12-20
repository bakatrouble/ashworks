//! `PublishSettings.xml` parsing (schema per FFDec's XFL
//! writer, reverse-engineered from Animate exports):
//! `<flash_profiles>` → `<flash_profile name current>` →
//! `PublishFormatProperties` / `PublishHtmlProperties` /
//! `PublishFlashProperties` sections whose children are
//! element-text values (`1`/`0`, numbers, strings).
//!
//! Typed fields cover only what lowering consumes or must
//! preserve for its downstream owner; every other authored
//! element survives in the section `raw` map (direct element
//! text only — nested structures such as `LibraryPath`
//! entries are not flattened).

use crate::error::XflError;
use crate::model::RawAttrs;
use crate::timeline::{attr, child, children_named, local, raw_attrs};
use crate::write_tokens::{attrs_of, concat, container, element, pair, raw, render, text};
use roxmltree::Node;
use std::collections::BTreeMap;

/// All publish profiles in a `PublishSettings.xml`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PublishSettings {
    pub profiles: Vec<PublishProfile>,
}

impl PublishSettings {
    /// The active profile: the first marked `current`, else
    /// the first profile (Animate marks exactly one).
    #[must_use]
    pub fn active(&self) -> Option<&PublishProfile> {
        self.profiles
            .iter()
            .find(|p| p.current)
            .or_else(|| self.profiles.first())
    }
}

/// One `<flash_profile>`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PublishProfile {
    pub name: Option<String>,
    pub current: bool,
    pub format: Option<PublishFormatProps>,
    pub flash: Option<PublishFlashProps>,
    pub html: Option<PublishHtmlProps>,
    pub raw_attrs: RawAttrs,
}

/// `PublishFormatProperties` (which output formats publish).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PublishFormatProps {
    /// `<flash>` value: whether the SWF itself publishes.
    pub flash_enabled: Option<bool>,
    /// Every direct element's text value, by local name.
    pub raw: BTreeMap<String, String>,
}

/// `PublishHtmlProperties` (HTML wrapper authoring settings;
/// no SWF-lowering effect, preserved raw only).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PublishHtmlProps {
    pub raw: BTreeMap<String, String>,
}

/// `PublishFlashProperties` (SWF publish settings).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PublishFlashProps {
    /// JPEG publish quality (0..=100); invalid authored text
    /// stays `None` here (the raw map keeps it; lowering gates).
    pub quality: Option<u8>,
    /// `<OmitTraceActions>` (adapter-owned downstream).
    pub omit_trace_actions: Option<bool>,
    /// `<OverrideSounds>1</OverrideSounds>`.
    pub override_sounds: bool,
    /// `<CompressMovie>` (header-owned downstream).
    pub compress_movie: Option<bool>,
    /// `<CompressionType>`: true = LZMA (header-owned).
    pub compression_type: Option<bool>,
    /// Target SWF `<Version>` (header-owned downstream).
    pub version: Option<u16>,
    /// `<DebuggingPermitted>` (debugger settings; preserved).
    pub debugging_permitted: Option<bool>,
    /// `<DocumentClass>` (adapter-owned downstream).
    pub document_class: Option<String>,
    /// `<AS3Strict>` strict-mode bit (adapter-owned
    /// downstream; see `strict_value` for the flag reading).
    pub as3_strict: Option<bool>,
    /// `<AS3Optimize>` (adapter-owned downstream).
    pub as3_optimize: Option<bool>,
    /// `<PackagePaths>` (preserved; no sourcepath consumer
    /// on the XFL generation path).
    pub package_paths: Option<String>,
    /// `<AS3PackagePaths>` (preserved, as above).
    pub as3_package_paths: Option<String>,
    /// Every direct element's text value, by local name.
    pub raw: BTreeMap<String, String>,
}

fn value_map(section: Node) -> BTreeMap<String, String> {
    section
        .children()
        .filter(Node::is_element)
        .filter_map(|c| {
            let text = c.text()?.trim().to_string();
            (!text.is_empty() || c.children().all(|g| !g.is_element()))
                .then_some((local(c).to_string(), text))
        })
        .collect()
}

fn bool_value(raw: &BTreeMap<String, String>, name: &str) -> Option<bool> {
    match raw
        .get(name)
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("1" | "true") => Some(true),
        Some("0" | "false") => Some(false),
        _ => None,
    }
}

/// `<AS3Strict>` value: Animate/FFDec write a small integer
/// flag set, not a plain boolean — genuine Animate profiles
/// carry `0` (strict unchecked) or `2` (strict checked, the
/// new-document default), and FFDec's XFL writer emits `2`
/// unconditionally (`XFLConverter.java:6582`). Read as flags:
/// bit 1 (2) is strict mode, bit 0 (1) is warnings mode (no
/// timeline-generation owner here; the raw text survives in
/// the section map). `true`/`false` spellings keep the plain
/// boolean reading. Anything else stays `None` so downstream
/// owners gate present-but-unparseable authored values.
fn strict_value(raw: &BTreeMap<String, String>) -> Option<bool> {
    match raw
        .get("AS3Strict")
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("true") => Some(true),
        Some("false") => Some(false),
        Some(text) => {
            let value: i64 = text.parse().ok()?;
            (0..=3).contains(&value).then_some(value & 2 != 0)
        }
        None => None,
    }
}

fn quality_value(raw: &BTreeMap<String, String>) -> Option<u8> {
    let value: i64 = raw.get("Quality")?.trim().parse().ok()?;
    u8::try_from(value).ok().filter(|v| *v <= 100)
}

fn parse_flash(section: Node) -> PublishFlashProps {
    let raw = value_map(section);
    PublishFlashProps {
        quality: quality_value(&raw),
        omit_trace_actions: bool_value(&raw, "OmitTraceActions"),
        override_sounds: bool_value(&raw, "OverrideSounds") == Some(true),
        compress_movie: bool_value(&raw, "CompressMovie"),
        compression_type: bool_value(&raw, "CompressionType"),
        version: raw.get("Version").and_then(|v| v.trim().parse().ok()),
        debugging_permitted: bool_value(&raw, "DebuggingPermitted"),
        document_class: raw
            .get("DocumentClass")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        as3_strict: strict_value(&raw),
        as3_optimize: bool_value(&raw, "AS3Optimize"),
        package_paths: raw
            .get("PackagePaths")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        as3_package_paths: raw
            .get("AS3PackagePaths")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        raw,
    }
}

/// Parse `PublishSettings.xml` text. Malformed XML errors;
/// a document with no profiles yields an empty profile list.
///
/// # Errors
/// [`XflError::Xml`] on malformed XML.
pub fn parse_publish_settings(text: &str, entry: &str) -> Result<PublishSettings, XflError> {
    let doc = roxmltree::Document::parse(text).map_err(|e| XflError::Xml {
        entry: entry.to_string(),
        message: e.to_string(),
    })?;
    let root = doc
        .root()
        .children()
        .find(Node::is_element)
        .unwrap_or_else(|| doc.root());
    let mut profiles = Vec::new();
    for node in children_named(root, "flash_profile") {
        let format = child(node, "PublishFormatProperties").map(|section| {
            let raw = value_map(section);
            PublishFormatProps {
                flash_enabled: bool_value(&raw, "flash"),
                raw,
            }
        });
        let flash = child(node, "PublishFlashProperties").map(parse_flash);
        let html = child(node, "PublishHtmlProperties").map(|section| PublishHtmlProps {
            raw: value_map(section),
        });
        profiles.push(PublishProfile {
            name: attr(node, "name").map(str::to_string),
            current: matches!(attr(node, "current"), Some("true" | "1")),
            format,
            flash,
            html,
            raw_attrs: raw_attrs(node),
        });
    }
    Ok(PublishSettings { profiles })
}

fn section_xml(tag: &str, section_raw: &BTreeMap<String, String>) -> genco_lang_xml::Tokens {
    let children: Vec<genco_lang_xml::Tokens> = section_raw
        .iter()
        .map(|(name, value)| element(name, &[], &text(value)))
        .collect();
    container(tag, &[pair("enabled", "true")], &children)
}

/// Serialize publish settings to
/// `PublishSettings.xml` text (writer half of
/// [`parse_publish_settings`]; section bodies
/// come from the preserved raw element maps,
/// so nested structures the parser does not
/// flatten — `LibraryPath` entries, QT/GIF/
/// PNG/JPEG/RNWK sections — are not emitted).
#[must_use]
pub fn publish_settings_to_xml(settings: &PublishSettings) -> String {
    let profiles: Vec<genco_lang_xml::Tokens> = settings
        .profiles
        .iter()
        .map(|profile| {
            let mut attrs = attrs_of(&profile.raw_attrs);
            if let Some(name) = &profile.name
                && !profile.raw_attrs.contains_key("name")
            {
                attrs.push(pair("name", name));
            }
            if profile.current && !profile.raw_attrs.contains_key("current") {
                attrs.push(pair("current", "true"));
            }
            let mut parts: Vec<genco_lang_xml::Tokens> = Vec::new();
            if let Some(format) = &profile.format {
                parts.push(section_xml("PublishFormatProperties", &format.raw));
            }
            if let Some(flash) = &profile.flash {
                parts.push(section_xml("PublishFlashProperties", &flash.raw));
            }
            if let Some(html) = &profile.html {
                parts.push(section_xml("PublishHtmlProperties", &html.raw));
            }
            element("flash_profile", &attrs, &concat(&parts))
        })
        .collect();
    let mut tokens = raw("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".to_string());
    tokens.append(container("flash_profiles", &[], &profiles));
    let mut out = render(&tokens);
    out.push('\n');
    out
}
