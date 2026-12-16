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
    flex2_compatible: bool,
}

impl Default for I18nAdapter {
    fn default() -> Self {
        Self {
            locales: vec!["en_US".to_string()],
            keep_generated: None,
            keep_embed_metadata: false,
            resource_hack: false,
            flex2_compatible: false,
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
mod generate;
mod props;

pub use emit::{emit_bundle_source, emit_bundle_source_typed, escape_as_string};
pub use props::{PropEntry, PropValue, parse_properties, parse_properties_detailed};

use diag::prop_diagnostics;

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
        let parsed = props::parse_properties_detailed(&text, self.flex2_compatible);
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

    // Slice 11 rung (b): i18n parse1 parses properties and
    // records on its own unit only — catalog-free.
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }

    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<crate::api::Parse1Prepared>> {
        self.two_phase_parse1_prepare(items, symbols, jobs)
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| unit.context.set("i18n.parse2", "ok"))
            .map_err(|message| fail(source, Stage::Parse2, message))
    }

    fn parse2_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| self.parse2(item.0, item.1))
    }

    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.analyze_with(source, pass, unit, symbols)
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let (program, code) = self.generate_prologue(source, unit)?;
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

    fn analyze_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        pass: u8,
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
        Some(pool.install(|| {
            use rayon::prelude::*;
            items
                .par_iter_mut()
                .map(|(source, unit)| self.analyze_with(source, pass, unit, symbols))
                .collect()
        }))
    }

    fn supports_generate_batch(&self) -> bool {
        true
    }

    fn generate_prepare_one(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        _symbols: &crate::SymbolTable,
    ) -> Result<crate::adapters::asc_lower::PreparedGenerate, CompileError> {
        self.prepare_generate(source, unit)
    }

    fn generate_emit_one(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, prepared)
    }

    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, &prepared)
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        crate::api::rayon_batch(items, jobs, |item| {
            self.generate_prepare_one(item.0, item.1, symbols)
        })
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_zip_mut(items, prepared, jobs, |item, prepared| {
            match prepared.as_ref() {
                Some(prepared) => self.generate_emit_one(item.0, item.1, prepared, symbols),
                None => Err(fail(
                    item.0,
                    Stage::Generate,
                    "missing prepared generate".to_string(),
                )),
            }
        })
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        crate::api::rayon_batch_mut(items, jobs, |item| self.postprocess(item.0, item.1))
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
