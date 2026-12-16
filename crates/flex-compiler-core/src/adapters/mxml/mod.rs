//! `MxmlCompiler` adapter: real `flex-mxml` parse plus DOM-to-AS3 codegen.

/// `MxmlCompiler` codegen path (slot [`CompilerSlot::Mxml`]).
///
/// `parse1` runs the real `flex-mxml` parser and records the document QName
/// plus `Script` imports. `generate` runs the real hand-rolled DOM-to-AS3
/// emitters (the `ClassDef.vm` port).
///
/// Analyze phases are no-ops here: MXML analysis runs over the *generated*
/// AS3 through the ASC adapter, exactly like `MxmlCompiler` delegating to
/// `As3Compiler` post-codegen.
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "debug/optimize/keep-embed/strict are independent compiler-configuration toggles, not a state machine"
)]
pub struct MxmlAdapter {
    /// Source path for package-form tags (`<f:x0/>`); `None` = unresolvable.
    source_path: Option<crate::SourcePath>,
    /// `-keep-generated-actionscript` config; `None` writes nothing.
    keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.debug`: debug names/metadata for generated units.
    debug: bool,
    /// `-compiler.optimize`: gates the go-to `file=` item via `!optimize`.
    optimize: bool,
    /// `-compiler.keep-as3-metadata` names `Embed` for generated units.
    keep_embed_metadata: bool,
    /// `-compiler.strict`: scope-set member operands when off.
    strict: bool,
    /// ABC cache: package-function dep filter (see ASC adapter).
    abc: crate::resolve::AbcCache,
    /// Compile target name (`MxmlDocument.getIsMain()`).
    main_source: Option<String>,
    /// `-compiler.show-binding-warnings`: gates binding warnings.
    show_binding_warnings: bool,
    /// `-compiler.warnings` master switch (binding warnings too).
    warnings: bool,
    /// In-compile MXML parse memo (slice 6): `parse_all_mxml`
    /// results by text hash, shared by parse1/parse2/generate.
    parse_memo: super::ParseMemo<flex_mxml::dom::Document>,
}

pub(super) mod component_tags;
mod constructors;
mod deps_refresh;
mod frame_factory;
mod generate;
mod kept;
mod parse;
mod parse1;
mod renderer_units;

use super::fail;
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

impl SubCompiler for MxmlAdapter {
    fn name(&self) -> &'static str {
        "mxml"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Mxml
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::MXML
    }

    // Slice 8: key framing covers harvest/seeding/scrape inputs.
    fn parse_caching_eligible(&self) -> bool {
        true
    }

    fn parse1_seeds_symbols(&self) -> bool {
        true
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        source
            .load_text()
            .map(|_| ())
            .map_err(|message| fail(source, Stage::Preprocess, message))?;
        parse::check_component_name(source)
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Slice 9: record every source-path probe this parse
        // touches; the records ride the FLXPARSE delta.
        let session = crate::resolve::ProbeSession::start();
        let result = self.parse1_inner(source, unit, symbols);
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes = probes;
        }
        result
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        // Re-parse to validate, mirroring the ASC adapter's tree release.
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse2, message))?;
        self.parse_memoized(source, &text).map(|_| {
            unit.context.set("mxml.parse2", "ok");
        })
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
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Slice 10: record generate-time source-path probes
        // (deps_refresh catalog lookups) for the generate delta.
        let session = crate::resolve::ProbeSession::start();
        let result = self.generate_inner(source, unit, symbols);
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes = probes;
        }
        result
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
