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
        unit.bytes = Some(bytes);
        unit.add_definition(file_stem(&source.name));
        Ok(())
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
        if unit.bytes.is_none() {
            let bytes =
                load_bytes(source).map_err(|message| fail(source, Stage::Generate, message))?;
            unit.bytes = Some(bytes);
        }
        Ok(())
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
