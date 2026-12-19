//! `AscAdapter::generate` body (split from `mod.rs` for the layout
//! cap and slice-5/6 parallelism): the sequential implementation,
//! shared verbatim by the trait `generate`, plus the slice-6
//! record/emit halves (`prepare_generate` / `emit_prepared_unit`)
//! the driver's `generate_batch` hooks compose. Takes no symbol
//! table — sequential `generate` ignored it too.
//!
//! Record/emit audit (slice 6; shared tail in
//! `asc_lower::finish_generate_with`): the *record* sub-steps —
//! extension passes over the lowered program, embed/bindable/
//! watcher/managed/host recording, the generate census, frame
//! metadata, the diagnostic render — read only the parsed
//! program, source text, and the unit snapshot (definitions for
//! watcher names, embed-class dedup base, source name). The
//! *emit* sub-steps read filled fields (`placeholders`,
//! `external_classes`, `interface_first_dep`, file-private rank,
//! ordinal, `mxml.extra_*` context) plus record outputs.
//! `prepare_generate` collects records as deltas without
//! mutating the unit; the driver replays fills + rank + cache
//! gate + record application serially in source order, then
//! emits in parallel (`driver/generate_parallel.rs`).

use super::super::parse_asc_with_expanded;
use super::AscAdapter;
use super::lower_asc_program;
use super::strip_trace::strip_trace_statements;
use crate::asc_lower::{emit_prepared, finish_generate_with, prepare_finish};
use flex_resolve::prepared::PreparedGenerate;
use flex_resolve::{CompilationUnit, CompileError, Source, Stage};

impl AscAdapter {
    /// Shared prologue: include-expanded parse, trace strip, and
    /// the diagnostic render of the lowered program.
    fn parse_for_generate(
        &self,
        source: &Source,
    ) -> Result<(asc_frontend::ast::Program, String, String), CompileError> {
        // Generate sees the same include-expanded text as every other phase
        // (included declarations must reach ABC, not just resolution), and
        // the same multi-error recovery: a direct `generate` call on a
        // broken unit reports every syntax diagnostic, exactly like
        // preprocess/parse1/analyze (`parse_asc_with`).
        let (rc, text, _) =
            parse_asc_with_expanded(source, Stage::Generate, &self.defines, self.memo())?;
        // `omitTrace` (`!debug && omit-trace-statements`, both reference
        // defaults): bare `trace(...)` calls become empty statements
        // (reference `NodeFactory.callExpression`).
        // Memoized parse returns a shared tree (slice 6): clone
        // once for the owned prologue result (strip mutates).
        let mut program = (*rc).clone();
        if self.omit_trace_statements && !self.debug {
            strip_trace_statements(&mut program);
        }
        let code = crate::ast::render(&lower_asc_program(&program));
        Ok((program, text, code))
    }

    /// Emission options from adapter config + the unit's filled
    /// context (built at emit time, after the driver's replay).
    fn emit_options(&self, unit: &CompilationUnit) -> flex_resolve::abc_emit::EmitOptions {
        flex_resolve::abc_emit::EmitOptions {
            strict: self.strict,
            debug: self.debug,
            omit_trace_statements: self.omit_trace_statements,
            omit_trace_authored: false,
            // `MetaDataEvaluator(debug, !optimize)`
            // (`As3Compiler.java:678-679`).
            go_to_file: !self.optimize,
            keep_embed_metadata: self.keep_embed_metadata,
            // Synthetic MXML renderer units (driver-flagged
            // `mxml.extra_document`) are MxmlCompiler documents in
            // Java, so their namespace-variable loads take the
            // MXML-document kind; plain .as / PreLink units keep
            // the package kind. `-keep-generated-actionscript`
            // forces AST generation off
            // (`CompilerConfiguration.java:1067-1071`;
            // `ImplementationCompiler.java:200-225`), and renderer
            // documents then compile from generated text like
            // plain .as units.
            mxml_document: unit.context.get("mxml.extra_document").is_some()
                && !self.keep_generated_actionscript,
            debug_line_map: None,
            source_eof_line: None,
            interface_first_dep: false,
            implements_entry_ordinal: unit.deps.implements_entry_ordinal,
            debug_ops: None,
            debug_file_verbatim: false,
            debug_relative_path: None,
            file_private_rank: None,
            // Renderer companions: Java document origin (see
            // `renderer_units::record`).
            emit_source_name: unit
                .context
                .get("mxml.extra_emit_source")
                .map(str::to_string),
            embed_css_asset: false,
        }
    }

    /// Sequential generate effects for one filled unit (see
    /// module doc for the record/emit audit).
    pub(super) fn generate_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        // FLEX-4 union: serial generate probes ride the payload
        // (overwrites analyze records; analyze delta already stored).
        let session = flex_resolve::resolve::ProbeSession::start();
        let result = self.generate_with_inner(source, unit);
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes = probes;
        }
        result
    }

    fn generate_with_inner(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        let (program, text, code) = self.parse_for_generate(source)?;
        unit.record_frame_metadata(&text);
        unit.generated.set_text(code);
        let opts = self.emit_options(unit);
        finish_generate_with(source, unit, &program, &text, opts)
    }

    /// Slice-6 record half: prepare deltas + patched program
    /// against the unit snapshot, mutating nothing.
    pub(super) fn prepare_generate(
        &self,
        source: &Source,
        unit: &CompilationUnit,
    ) -> Result<PreparedGenerate, CompileError> {
        // FLEX-4 union: record-phase probes via the prepared
        // entry (worker-thread session, applied at replay).
        let session = flex_resolve::resolve::ProbeSession::start();
        let result = self.prepare_generate_inner(source, unit);
        let probes = session.finish();
        let mut prepared = result?;
        prepared.probes = probes;
        Ok(prepared)
    }

    fn prepare_generate_inner(
        &self,
        source: &Source,
        unit: &CompilationUnit,
    ) -> Result<PreparedGenerate, CompileError> {
        let (program, text, code) = self.parse_for_generate(source)?;
        let mut prepared = prepare_finish(source, unit, &program, &text, None)?;
        let (extras, loader) = flex_resolve::unit::frame_metadata_deltas(&text);
        prepared.set_prologue(code, extras, loader);
        Ok(prepared)
    }

    /// Slice-6 emit half: build options from the filled unit and
    /// emit ABC from the prepared tree.
    pub(super) fn emit_prepared_unit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: &PreparedGenerate,
    ) -> Result<(), CompileError> {
        let opts = self.emit_options(unit);
        emit_prepared(source, unit, prepared, opts)
    }
}
