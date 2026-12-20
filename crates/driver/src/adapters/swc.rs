//! `AbcCompiler` adapter: SWC `library.swf` passthrough (`flex-swc` fed).

use super::{fail, file_stem};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `AbcCompiler` ABC passthrough fed by `flex-swc` (slot [`CompilerSlot::Abc`]).
///
/// Real SWC compilation units arrive with their `library.swf` bytes; this
/// adapter passes them through untouched (mirrors `AbcCompiler`, which does
/// no parse/analyze work). Catalog → symbol-table seeding lives in
/// [`crate::resolve::SwcLibpath`], not here.
#[derive(Debug, Default)]
pub struct SwcAdapter;

impl SwcAdapter {
    #[must_use]
    pub fn new() -> Self {
        SwcAdapter
    }
}

/// Raw bytes for a (possibly binary) source: inline text, `file_path`, or
/// `name` as a path.
pub fn load_bytes(source: &Source) -> Result<Vec<u8>, String> {
    if let Some(text) = &source.inline_text {
        return Ok(text.clone().into_bytes());
    }
    if let Some(path) = &source.file_path {
        return std::fs::read(path).map_err(|err| format!("cannot read {}: {err}", path.display()));
    }
    let path = std::path::Path::new(&source.name);
    if path.exists() {
        return std::fs::read(path).map_err(|err| format!("cannot read {}: {err}", source.name));
    }
    Err(format!("no bytes available for {}", source.name))
}

impl SubCompiler for SwcAdapter {
    fn name(&self) -> &'static str {
        "swc"
    }

    // `parse1` is a pure bytes passthrough (content-framed).
    fn parse_caching_eligible(&self) -> bool {
        true
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Abc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::ABC
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        load_bytes(source)
            .map(|_| ())
            .map_err(|message| fail(source, Stage::Preprocess, message))
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let bytes = load_bytes(source).map_err(|message| fail(source, Stage::Parse1, message))?;
        unit.generated.set_bytes(bytes);
        unit.defs
            .add_top_level(flex_ids::QName::parse_any(&file_stem(&source.name)));
        Ok(())
    }

    // Slice 11 rung (b): SWC parse1 is `load_bytes` + own
    // definition only — catalog-free, two-phase eligible.
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }

    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<flex_resolve::api::Parse1Prepared>> {
        Some(self.two_phase_parse1_prepare(items, symbols, jobs))
    }

    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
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
        // Passthrough: bytes were captured in `parse1` (mirrors `AbcCompiler`
        // emitting the loaded ABC unchanged).
        if unit.generated.bytes().is_none() {
            let bytes =
                load_bytes(source).map_err(|message| fail(source, Stage::Generate, message))?;
            unit.generated.set_bytes(bytes);
        }
        Ok(())
    }

    // Slice 9: passthrough split. `generate` is a no-op when
    // parse1 already captured bytes (the driver-normal path);
    // the split exists so SWC units don't poison mixed-sweep
    // admission, not for speedup. Prepare loads bytes only on
    // the bytes-absent edge path; emit assigns them.
    fn supports_generate_batch(&self) -> bool {
        true
    }

    fn generate_prepare_one(
        &self,
        source: &Source,
        unit: &CompilationUnit,
        _symbols: &crate::SymbolTable,
    ) -> Result<flex_resolve::prepared::PreparedGenerate, CompileError> {
        let payload = if unit.generated.has_bytes() {
            None
        } else {
            Some(std::sync::Arc::new(
                load_bytes(source).map_err(|message| fail(source, Stage::Generate, message))?,
            ))
        };
        Ok(flex_resolve::prepared::PreparedGenerate::payload_only(
            payload,
        ))
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<flex_resolve::prepared::PreparedGenerate, CompileError>>> {
        Some(flex_resolve::pool::rayon_batch(items, jobs, |item| {
            self.generate_prepare_one(item.0, item.1, symbols)
        }))
    }

    fn generate_emit_one(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        prepared: &flex_resolve::prepared::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        if let Some(bytes) = prepared.payload() {
            unit.generated.set_bytes((**bytes).clone());
        }
        Ok(())
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<flex_resolve::prepared::PreparedGenerate>],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(flex_resolve::pool::rayon_batch_zip_mut(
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

    fn generate_emit(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        prepared: flex_resolve::prepared::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        if let Some(bytes) = prepared.payload() {
            unit.generated.set_bytes((**bytes).clone());
        }
        Ok(())
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        Some(flex_resolve::pool::rayon_batch_mut(items, jobs, |item| {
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
