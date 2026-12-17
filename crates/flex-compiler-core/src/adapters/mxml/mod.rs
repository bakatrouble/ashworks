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
    /// Source path used to answer package-form child tags (`<f:x0/>` under
    /// `fxg.views.*`); `None` keeps those tags unresolvable.
    source_path: Option<crate::SourcePath>,
    /// `-keep-generated-actionscript` config (`ImplementationCompiler` /
    /// `InterfaceCompiler` write sites); `None` writes nothing.
    keep_generated: Option<crate::codegen::PreLinkConfig>,
    /// `-compiler.debug`: debug names/metadata and `Debug*` ops (with
    /// generated lines mapped back to MXML lines) for generated units.
    debug: bool,
    /// `-compiler.optimize` (effective default on,
    /// `frameworks/flex-config.xml:117`): gates the go-to-definition
    /// `file=` item via `!optimize` (`As3Compiler.java:678-679`).
    optimize: bool,
    /// `-compiler.keep-as3-metadata` names `Embed` (`BytecodeEmitter`
    /// `keepEmbed` gate) for generated units.
    keep_embed_metadata: bool,
    /// `-compiler.strict` (reference default on): generated-unit
    /// member references take scope-set operands when off (see
    /// `abc::Emitter::set_strict`), like plain-AS units delegating
    /// to `As3Compiler` under the same configuration.
    strict: bool,
    /// ABC cache: package-function dep filter (see ASC adapter).
    abc: crate::resolve::AbcCache,
    /// Compile target name (`MxmlDocument.getIsMain()`).
    main_source: Option<String>,
    /// `-compiler.show-binding-warnings` (default on,
    /// `CompilerConfiguration.java:1604-1619`): gates the data-binding
    /// first-pass warnings (`ImplementationCompiler.java:111`;
    /// `DataBindingFirstPassEvaluator.java:543,1033`).
    show_binding_warnings: bool,
    /// `-compiler.warnings` master switch (binding warnings too).
    warnings: bool,
    /// In-compile MXML parse memo (slice 6): shared by
    /// parse1/parse2/generate.
    parse_memo: super::ParseMemo<flex_mxml::dom::Document>,
    /// `-define=NS::name,value` pairs: generated-code and script-body
    /// parses run under the same config vars as plain `.as` units.
    defines: Vec<(String, String)>,
    /// Compiling against `airglobal.swc`
    /// (`CompilerConfiguration.getCompilingForAIR`): MXML generation
    /// seeds the AIR-only implicit imports.
    compiling_for_air: bool,
}

pub(super) mod component_tags;
mod constructors;
mod deps_refresh;
mod frame_factory;
mod generate;
mod kept;
mod parse;
mod parse1;
pub(crate) mod renderer_units;
mod seed_imports;
use renderer_units::record_generated_context;

use super::asc_lower::finish_generate_with;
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
        // Slice 12 composition (see parse1.rs), wrapped in the
        // slice-9 probe session (serial path; batch2 two-phase
        // runs only with the cache off — driver/batch2.rs).
        let session = crate::resolve::ProbeSession::start();
        let result = (|| {
            let doc = self.parse1_prepare_with(source, unit)?;
            self.parse1_tail_with(source, unit, symbols, &doc)
        })();
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes = probes;
        }
        result
    }

    // Slice 12 rung (a): MXML parse1 splits catalog-free
    // prepare (payload = parsed document) from the catalog
    // tail (seeding, component model, validations).
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }

    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<crate::api::Parse1Prepared>> {
        crate::api::rayon_batch_mut(items, jobs, |item| {
            self.parse1_prepare_with(item.0, item.1)
                .map(|doc| Some(Box::new(doc) as Box<dyn std::any::Any + Send>))
        })
    }

    fn parse1_tail(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
        payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CompileError> {
        let Some(payload) = payload else {
            return Err(fail(
                source,
                Stage::Parse1,
                "missing prepared document".to_string(),
            ));
        };
        let doc = payload
            .downcast::<flex_mxml::dom::Document>()
            .map_err(|_| {
                fail(
                    source,
                    Stage::Parse1,
                    "invalid prepared document".to_string(),
                )
            })?;
        self.parse1_tail_with(source, unit, symbols, &doc)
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
        // Runs over generated AS3 via the ASC pipeline in the real driver.
        Ok(())
    }

    #[allow(
        clippy::too_many_lines,
        reason = "single MXML generate pass (parse, codegen, renderer units, deps, emit)"
    )]
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Slice 10 union: recorded generate probes
        // (deps_refresh catalog lookups) ride the delta.
        let session = crate::resolve::ProbeSession::start();
        let result = (|| {
            let (program, code, debug_line_map) = self.generate_prologue(source, unit, symbols)?;
            finish_generate_with(
                source,
                unit,
                &program,
                &code,
                self.emit_options(debug_line_map),
            )
        })();
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes = probes;
        }
        result
    }

    fn parse2_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            use rayon::prelude::*;
            items
                .par_iter_mut()
                .map(|(source, unit)| self.parse2(source, unit))
                .collect()
        }))
    }

    fn supports_generate_batch(&self) -> bool {
        true
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            use rayon::prelude::*;
            items
                .par_iter()
                .map(|(source, unit)| self.prepare_generate(source, unit, symbols))
                .collect()
        }))
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            use rayon::prelude::*;
            items
                .par_iter_mut()
                .zip(prepared.par_iter_mut())
                .map(|((source, unit), prepared)| match prepared.as_ref() {
                    Some(prepared) => self.emit_prepared_unit(source, unit, prepared),
                    None => Err(fail(
                        source,
                        Stage::Generate,
                        "missing prepared generate".to_string(),
                    )),
                })
                .collect()
        }))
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

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            use rayon::prelude::*;
            items
                .par_iter_mut()
                .map(|(source, unit)| self.postprocess(source, unit))
                .collect()
        }))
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
