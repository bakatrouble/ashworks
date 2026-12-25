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

use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use ash_as3::asc_lower::finish_generate_with;

mod constructors;
pub use constructors::I18nAdapter;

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

    // Slice 7: `parse1` is text+options pure (locale definitions,
    // bundle name, entry count) and writes only the unit. Its
    // one filesystem probe — `Embed` source existence in
    // `prop_diagnostics` — only gates the error path (never
    // cached), and resolvable embed files are content-framed by
    // the literal scan (`source=`/positional), so a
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
        ash_prelink::diag::push_blocks(&mut unit.diags, warnings);
        let short = bundle_short_name(&source.name);
        // One definition per configured locale (mirrors the per-locale
        // class names `transform` generates from one source).
        for locale in &self.locales {
            unit.defs
                .add_top_level(ash_ids::QName::parse_any(&bundle_class_name(
                    locale, &short,
                )));
        }
        unit.assets
            .add_resource_bundle(ash_ids::QName::from_parts("", &short));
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
    ) -> Option<Vec<ash_resolve::api::Parse1Prepared>> {
        Some(self.two_phase_parse1_prepare(items, symbols, jobs))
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
        Some(ash_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            self.parse2(item.0, item.1)
        }))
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
        let pool = crate::pool::resolve_pool(jobs, items.len());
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
    ) -> Result<ash_resolve::prepared::PreparedGenerate, CompileError> {
        self.prepare_generate(source, unit)
    }

    fn generate_emit_one(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &ash_resolve::prepared::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, prepared)
    }

    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: ash_resolve::prepared::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, &prepared)
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<ash_resolve::prepared::PreparedGenerate, CompileError>>> {
        Some(ash_resolve::pool::rayon_batch(items, jobs, |item| {
            self.generate_prepare_one(item.0, item.1, symbols)
        }))
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<ash_resolve::prepared::PreparedGenerate>],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(ash_resolve::pool::rayon_batch_zip_mut(
            items,
            prepared,
            jobs,
            |item, prepared| match prepared.as_ref() {
                Some(prepared) => self.generate_emit_one(item.0, item.1, prepared, symbols),
                None => Err(fail(
                    item.0,
                    Stage::Generate,
                    "missing prepared generate".to_string(),
                )),
            },
        ))
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(ash_resolve::pool::rayon_batch_mut(items, jobs, |item| {
            self.postprocess(item.0, item.1)
        }))
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.generated.bytes().is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}
