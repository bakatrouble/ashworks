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
//! * Resolvable `@Embed` values (`AtEmbed`) stay verbatim text:
//!   `archiveClassesAndAssets` transcoding is `flex-media` work.
//!   Unresolvable embed sources log the Java `InvalidEmbed` error
//!   twice (`AtEmbed.java:492-493` legacy double-log plus
//!   `create(...):263`).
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
    keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
    /// `-compiler.resource-hack` (`CompilerConfiguration.java:1502-1520`):
    /// bundle constructors call `super()` with no arguments.
    resource_hack: bool,
    /// Compatibility version below 3.0 (`PropertyText.flex2Compatible`,
    /// `MxmlConfiguration.VERSION_3_0`): `=`-only terminators, bad-char
    /// removal, unescaped codegen. Unreachable via `bin/mxmlc` (the
    /// accepted major range is 3..=4, `MxmlConfiguration.java:69-70`).
    flex2_compatible: bool,
    /// In-compile properties-parse memo (slice 6), shared across
    /// clones (`Arc`): parse1/analyze1/generate parse identically.
    parse_memo: std::sync::Arc<super::ParseMemo<props::ParsedProperties>>,
}

impl Default for I18nAdapter {
    fn default() -> Self {
        Self {
            locales: vec!["en_US".to_string()],
            keep_generated: None,
            keep_embed_metadata: false,
            resource_hack: false,
            flex2_compatible: false,
            parse_memo: std::sync::Arc::new(super::ParseMemo::new()),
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
                resource_hack: false,
                flex2_compatible: false,
                parse_memo: std::sync::Arc::new(super::ParseMemo::new()),
            }
        }
    }

    /// Adapter that also writes kept bundle sources under
    /// `-keep-generated-actionscript` (`I18nCompiler` write site).
    #[must_use]
    pub fn with_keep_generated(mut self, config: crate::codegen::PreLinkConfig) -> Self {
        self.keep_generated = Some(config);
        self
    }

    /// Set the `Embed` keep gate for generated-unit emission.
    #[must_use]
    pub fn with_keep_embed_metadata(mut self, keep: bool) -> Self {
        self.keep_embed_metadata = keep;
        self
    }

    /// Set the `-compiler.resource-hack` gate (`I18nCompiler.codegenSuper`,
    /// `I18nCompiler.java:417-432`).
    #[must_use]
    pub fn with_resource_hack(mut self, hack: bool) -> Self {
        self.resource_hack = hack;
        self
    }

    /// Set flex2 compatibility from the mxml compatibility-version
    /// string (packed `< VERSION_3_0`, `0x03000000`, like
    /// `MxmlConfiguration.getCompatibilityVersion`).
    #[must_use]
    pub fn with_compatibility_version(mut self, version: Option<&str>) -> Self {
        self.flex2_compatible = version.is_some_and(|v| {
            let mut triple = [0u32; 3];
            for (slot, part) in triple.iter_mut().zip(v.split('.')) {
                match part.trim().parse::<u32>() {
                    Ok(value) => *slot = value,
                    Err(_) => return false,
                }
            }
            let packed = (triple[0] << 24) + (triple[1] << 16) + triple[2];
            packed != 0 && packed < 0x0300_0000
        });
        self
    }
}

impl I18nAdapter {
    /// Memoized properties parse (slice 6): parse1/analyze1/
    /// generate parse the identical text under the same
    /// flex2-compatibility flag (keyed here).
    fn memoized_parse(&self, text: &str) -> std::sync::Arc<props::ParsedProperties> {
        let key = super::memo_text_key(text, &[u8::from(self.flex2_compatible)]);
        if let Some(hit) = self.parse_memo.get(key) {
            return hit;
        }
        let rc = std::sync::Arc::new(props::parse_properties_detailed(
            text,
            self.flex2_compatible,
        ));
        self.parse_memo.insert(key, std::sync::Arc::clone(&rc));
        rc
    }

    /// `(hits, misses)` of the in-compile parse memo (slice 6).
    #[must_use]
    pub fn parse_memo_stats(&self) -> (u64, u64) {
        self.parse_memo.stats()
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

mod diag;
mod emit;
mod props;

pub use emit::{emit_bundle_source, emit_bundle_source_typed, escape_as_string};
pub use props::{PropEntry, PropValue, parse_properties, parse_properties_detailed};

use diag::prop_diagnostics;

impl SubCompiler for I18nAdapter {
    fn name(&self) -> &'static str {
        "i18n"
    }

    // Slice 7: `parse1` is text+options pure (locale definitions,
    // bundle name, entry count) and writes only the unit. Its
    // one filesystem probe — `Embed` source existence in
    // `prop_diagnostics` — only gates the error path (never
    // cached), and resolvable embed files are content-framed by
    // the slice-3 literal scan (`source=`/positional), so a
    // deletion changes the parse key and re-errors live.
    fn parse_caching_eligible(&self) -> bool {
        true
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
        let parsed = self.memoized_parse(&text);
        let warnings = prop_diagnostics(source, &text, &parsed)?;
        unit.diagnostics.extend(warnings);
        let short = bundle_short_name(&source.name);
        // One definition per configured locale (mirrors the per-locale
        // class names `transform` generates from one source).
        for locale in &self.locales {
            unit.add_definition(bundle_class_name(locale, &short));
        }
        unit.add_resource_bundle(short);
        unit.context
            .set("i18n.entries", parsed.entries.len().to_string());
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
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Java `I18nCompiler.analyze2` transfers the ASC unit's
        // dependencies (`I18nCompiler.java:506-522`): harvest the
        // generated bundle program's referenced definitions the same
        // way `AscAdapter.analyze` does, so `ClassReference` imports
        // and the `ResourceBundle` superclass reach the link graph.
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, Stage::Analyze1, message))?;
            let parsed = self.memoized_parse(&text);
            let short = bundle_short_name(&source.name);
            let package = bundle_package(&source.name);
            let per_locale: Vec<(String, Vec<PropEntry>)> = self
                .locales
                .iter()
                .map(|locale| (locale.clone(), parsed.entries.clone()))
                .collect();
            let code = emit_bundle_source_typed(
                &package,
                &short,
                &per_locale,
                self.resource_hack,
                self.flex2_compatible,
            );
            if let Ok(program) = asc_frontend::parser::parse(&code) {
                let catalog = crate::resolve::SymbolCatalog::new(symbols);
                let mut resolver = asc_frontend::semantics::Resolver::new();
                resolver.add_source(&source.name, &program);
                for dep in resolver.referenced_definitions(Some(&catalog)) {
                    if !crate::resolve::is_wildcard_spec(&dep.qname) {
                        unit.add_dependency_kinded(dep.qname, dep.kind.code());
                    }
                }
            }
        }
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
        let parsed = self.memoized_parse(&text);
        let _ = prop_diagnostics(source, &text, &parsed)?;
        let short = bundle_short_name(&source.name);
        let package = bundle_package(&source.name);
        let per_locale: Vec<(String, Vec<PropEntry>)> = self
            .locales
            .iter()
            .map(|locale| (locale.clone(), parsed.entries.clone()))
            .collect();
        let code = emit_bundle_source_typed(
            &package,
            &short,
            &per_locale,
            self.resource_hack,
            self.flex2_compatible,
        );
        if let Some(config) = &self.keep_generated {
            // `FileUtils.writeClassToFile(generatedDir, packageName,
            // shortName + "_properties.as", code)`.
            let name = crate::codegen::generated_name(&package, &short, "_properties.as");
            let _ = crate::codegen::maybe_keep_generated(config, &name, false, &code);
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
