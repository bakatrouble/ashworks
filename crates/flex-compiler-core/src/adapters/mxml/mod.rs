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
}

pub(super) mod component_tags;
mod constructors;
mod deps_refresh;
mod frame_factory;
mod generate;
mod kept;
mod parse;
mod renderer_units;
use renderer_units::record_generated_context;

use super::asc_lower::finish_generate_with;
use super::embed;
use super::mxml_model;
use super::{dotted, fail};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use parse::parse_all_mxml;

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
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse1, message))?;
        super::mxml_styles::check_mxml_styles(source, &text)?;
        let doc = parse_all_mxml(source, &text)?;
        // `MxmlScanner.processingInstruction` warnings ride the unit
        // diagnostics (file-level shape, printed in driver order).
        for data in &doc.pi_warnings {
            let path = embed::display_path(source);
            unit.diagnostics.push(format!(
                "{path}: Warning: Unexpected processing instruction encountered and will be ignored. Found: {data}"
            ));
        }
        super::mxml_script_src::validate_script_sources(source, &doc)?;
        // External `<fx:XML source="…">` files resolve at analysis time
        // (`SyntaxAnalyzer.analyze(XMLNode)`), before transcoding.
        let xml_errors = super::external_xml::validate_external_xml(source, &doc);
        if !xml_errors.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &xml_errors,
            ));
        }
        // Component-model collection (including builder attribute rules)
        // runs before transcoding/binding validation: the reference
        // builder rejects those initializers itself, so binding
        // analysis never sees them.
        let (package, class) = self.derive(&source.name);
        unit.add_definition(dotted(&package, &class));
        for import in mxml_model::script_imports(&doc) {
            // Wildcard specs never become deps (link-side package expansion
            // over-links); precise names are recomputed in `generate` over
            // the generated AS3. Explicit imports stay as the pre-generate
            // hint for source-path discovery.
            if !crate::resolve::is_wildcard_spec(&import) {
                unit.add_dependency(import);
            }
        }
        parse::seed_source_path_imports(&doc, &text, symbols, self.source_path.as_ref());
        unit.context.set("mxml.class", format!("{package}.{class}"));
        parse::harvest_root_attrs(unit, &doc, parse::absolute_source_path(source).as_deref());
        let unresolved = mxml_model::collect_component_model(
            unit,
            source,
            &text,
            &doc,
            symbols,
            self.source_path.as_ref(),
        );
        if !unresolved.is_empty() {
            return Err(mxml_model::render_validation_errors(
                source,
                &text,
                &unresolved,
            ));
        }
        self.record_frame_factory(&doc, unit, symbols);
        // Transcoding and binding validation run on the parsed document
        // (parse errors keep their existing shape and position in the
        // pipeline; these passes only fire on well-formed documents).
        embed::validate_mxml_embeds(source, &text, symbols)?;
        super::bindings::validate_mxml_bindings(
            source,
            &text,
            symbols,
            self.source_path.as_ref(),
            unit,
            self.show_binding_warnings && self.warnings,
        )?;
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        // Re-parse to validate, mirroring the ASC adapter's tree release.
        let text = source
            .load_text()
            .map_err(|message| fail(source, Stage::Parse2, message))?;
        parse_all_mxml(source, &text).map(|_| {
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
        let (program, code, debug_line_map) = self.generate_prologue(source, unit, symbols)?;
        finish_generate_with(
            source,
            unit,
            &program,
            &code,
            self.emit_options(debug_line_map),
        )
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
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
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
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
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
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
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
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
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
