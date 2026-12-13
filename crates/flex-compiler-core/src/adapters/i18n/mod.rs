//! `I18nCompiler` adapter: `.properties` → `ResourceBundle` subclasses.
//!
//! Java counterparts: `flex2.compiler.i18n.I18nCompiler`
//! (`parse1` per-locale `TranslationInfo` via `PropertyTranslationFormat`,
//! `transform` codegen of one `<locale>$<short>_properties` class per
//! locale extending `mx.resources.ResourceBundle`), `I18nUtils.getClassName`
//! (`{locale}${bundle}_properties`) and `bundleNameFromClassName`.
//!
//! Each `.properties` source compiles to one AS3 unit containing one
//! generated class per configured locale (like `transform(Source,
//! TranslationInfo[])` emitting every locale into a single `TextFile`).
//! The classes feed the normal ASC → ABC path via `finish_generate_with`, so
//! link input is genuine ABC. Per-locale bundle *files*
//! (`ResourceBundlePath`: `locale/en_US/foo.properties`) arrive as separate
//! sources; each contributes its own locale entry and all locales merge in
//! `generate` through the configured locale list (missing locale files
//! contribute empty content, like a missing translation set).
//!
//! Deliberate gaps (noted, not hidden):
//!
//! * `@Embed` in values (`AtEmbed`, `ClassReference`) stays verbatim text:
//!   `archiveClassesAndAssets` transcoding is `flex-media` work.
//! * `I18nCompiler`'s `generatedDir` write goes through
//!   `PreLinkConfig.keep_generated` like the other generated units.

use super::asc_lower::finish_generate_with;
use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `I18nCompiler` codegen path (slot [`CompilerSlot::I18n`]).
#[derive(Debug, Clone)]
pub struct I18nAdapter {
    /// `-locale` values (default `en_US`, like the shipped config).
    pub locales: Vec<String>,
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    keep_generated: Option<crate::generated::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
}

impl Default for I18nAdapter {
    fn default() -> Self {
        Self {
            locales: vec!["en_US".to_string()],
            keep_generated: None,
            keep_embed_metadata: false,
        }
    }
}

impl I18nAdapter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_locales(locales: Vec<String>) -> Self {
        if locales.is_empty() {
            Self::default()
        } else {
            Self {
                locales,
                keep_generated: None,
                keep_embed_metadata: false,
            }
        }
    }

    /// Adapter that also writes kept bundle sources under
    /// `-keep-generated-actionscript` (`I18nCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::generated::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }
}

/// Bundle short name from a source path (`core.properties` → `core`).
#[must_use]
pub fn bundle_short_name(source_name: &str) -> String {
    file_stem(source_name)
}

/// Compiled bundle class name (`I18nUtils.getClassName`):
/// `<locale>$<bundle>_properties` (e.g. `en_US$core_properties`).
#[must_use]
pub fn bundle_class_name(locale: &str, bundle: &str) -> String {
    format!("{locale}${bundle}_properties")
}

/// Package for the generated unit: parent directories joined with `.`
/// (sanitized like the MXML adapter), dropping everything through the
/// `locale` segment and a trailing locale dir
/// (`locale/en_US/foo.properties` → `""`; absolute framework paths
/// anchor at `locale` too, like the reference's relative path).
#[must_use]
pub fn bundle_package(source_name: &str) -> String {
    let normalized = source_name.replace('\\', "/");
    let mut parts: Vec<&str> = normalized.split('/').collect();
    parts.pop();
    if let Some(locale_at) = parts.iter().position(|part| *part == "locale") {
        parts.drain(..=locale_at);
    }
    let mut cleaned: Vec<String> = Vec::new();
    for part in parts {
        if !part.is_empty() {
            cleaned.push(part.to_string());
        }
    }
    // Drop a trailing locale dir (`en_US`, `ja_JP`).
    if let Some(last) = cleaned.last()
        && is_locale_dir(last)
    {
        cleaned.pop();
    }
    cleaned
        .into_iter()
        .map(|p| sanitize_segment(&p))
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

fn is_locale_dir(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    bytes.len() == 5
        && bytes[2] == b'_'
        && bytes[..2].iter().all(u8::is_ascii_alphabetic)
        && bytes[3..].iter().all(u8::is_ascii_alphabetic)
}

fn sanitize_segment(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for (index, char) in part.chars().enumerate() {
        if char.is_ascii_alphanumeric() || char == '_' {
            if index == 0 && char.is_ascii_digit() {
                out.push('_');
            }
            out.push(char);
        } else if out.is_empty() || !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

mod order;
mod props;

pub use props::parse_properties;

/// Escape a value for an AS3 double-quoted string literal (port of
/// `I18nCompiler.escape` / `StringUtils.formatString` for the literal
/// subset: backslash, quote, newline, carriage return).
#[must_use]
pub fn escape_as_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

/// Emit the generated AS3 for one bundle short name across locales: a
/// single `package` block with one `ResourceBundle` subclass per locale
/// (port of `I18nCompiler.transform(Source, TranslationInfo[])`).
#[must_use]
pub fn emit_bundle_source(
    package: &str,
    short: &str,
    per_locale: &[(String, Vec<(String, String)>)],
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "package {package}");
    out.push_str("{\n\n");
    out.push_str("import mx.resources.ResourceBundle;\n\n");
    for (locale, entries) in per_locale {
        let class_name = bundle_class_name(locale, short);
        out.push_str("[ExcludeClass]\n\n");
        let _ = writeln!(out, "public class {class_name} extends ResourceBundle");
        out.push_str("{\n");
        let _ = writeln!(out, "    public function {class_name}()");
        out.push_str("    {\n");
        let _ = writeln!(out, "        super(\"{locale}\", \"{short}\");");
        out.push_str("    }\n\n");
        out.push_str("    override protected function getContent():Object\n");
        out.push_str("    {\n");
        out.push_str("        var content:Object =\n");
        out.push_str("        {\n");
        // Java iterates the `Properties` entry set (modern JDKs back
        // it with a `ConcurrentHashMap`): bucket order over first-seen
        // keys (later duplicates overwrite in place).
        let mut deduped: Vec<(String, String)> = Vec::new();
        for (key, value) in entries {
            if let Some(slot) = deduped.iter_mut().find(|(known, _)| known == key) {
                slot.1.clone_from(value);
            } else {
                deduped.push((key.clone(), value.clone()));
            }
        }
        let keys: Vec<String> = deduped.iter().map(|(key, _)| key.clone()).collect();
        let ordered: Vec<&(String, String)> = order::chm_iteration_order(&keys)
            .into_iter()
            .map(|index| &deduped[index])
            .collect();
        for (index, (key, value)) in ordered.iter().enumerate() {
            let comma = if index + 1 < ordered.len() { "," } else { "" };
            let _ = writeln!(
                out,
                "            \"{}\": \"{}\"{comma}",
                escape_as_string(key),
                escape_as_string(value)
            );
        }
        out.push_str("        };\n");
        out.push_str("        return content;\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }
    out.push_str("}\n");
    out
}

impl SubCompiler for I18nAdapter {
    fn name(&self) -> &'static str {
        "i18n"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::I18n
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::PROPERTIES
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| ())
            .map_err(|message| fail(source, Stage::Preprocess, message))
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        let entries = parse_properties(&text);
        let short = bundle_short_name(&source.name);
        // One definition per configured locale (mirrors the per-locale
        // class names `transform` generates from one source).
        for locale in &self.locales {
            unit.add_definition(bundle_class_name(locale, &short));
        }
        unit.add_resource_bundle(short);
        unit.context.set("i18n.entries", entries.len().to_string());
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| unit.context.set("i18n.parse2", "ok"))
            .map_err(|message| fail(source, Stage::Parse2, message))
    }

    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        let entries = parse_properties(&text);
        let short = bundle_short_name(&source.name);
        let package = bundle_package(&source.name);
        let per_locale: Vec<(String, Vec<(String, String)>)> = self
            .locales
            .iter()
            .map(|locale| (locale.clone(), entries.clone()))
            .collect();
        let code = emit_bundle_source(&package, &short, &per_locale);
        if let Some(config) = &self.keep_generated {
            // `FileUtils.writeClassToFile(generatedDir, packageName,
            // shortName + "_properties.as", code)`.
            let name = crate::generated::generated_name(&package, &short, "_properties.as");
            let _ = crate::generated::maybe_keep_generated(config, &name, false, &code);
        }
        let program = asc_frontend::parser::parse(&code)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        unit.generated_text = Some(code.clone());
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            crate::abc_emit::EmitOptions {
                keep_embed_metadata: self.keep_embed_metadata,
                ..Default::default()
            },
        )
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.bytes.is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}
