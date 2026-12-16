//! `AscAdapter::generate` body (split from `mod.rs` for the layout
//! cap and slice-5 parallelism): the sequential implementation,
//! shared verbatim by the trait `generate` and the
//! `generate_batch` hook. Takes no symbol table — sequential
//! `generate` ignored it too; the driver fills the unit fields
//! emission reads (placeholders, external classes, implements
//! ordinal, first-interface mark, ticket, extra context) before
//! either path runs.
//!
//! Record/emit split audit (slice 5; the shared tail is
//! `asc_lower::finish_generate_with`): the *record* sub-steps —
//! extension passes over the lowered program, embed/bindable/
//! watcher/managed/host dependency recording, the generate
//! census, frame metadata — read only the parsed program, the
//! source text, and the unit's own pre-generate fields. The
//! *emit* sub-steps read filled fields (`unit.placeholders`,
//! `unit.external_classes`, `unit.interface_first_dep`,
//! `unit.file_private_ticket`, `unit.implements_entry_ordinal`)
//! plus record-phase outputs (`embed_classes` for stripping).
//! The driver therefore admits parallel emission only when the
//! fills are replay-exact (see `driver/generate_parallel.rs`):
//! no `[Embed]`/include text in pending sources (recorded embeds
//! stay empty), no `trace`-named defined class (generate-census
//! strip divergence), no pending `IEventDispatcher` interface
//! (the one kinded dep generate adds), ticket-inert pre-link, no
//! persistent cache. Everything else takes the serial path.

use super::super::asc_lower::finish_generate_with;
use super::super::parse_asc_with_expanded;
use super::AscAdapter;
use super::lower_asc_program;
use super::strip_trace::strip_trace_statements;
use crate::{CompilationUnit, CompileError, Source, Stage};

impl AscAdapter {
    /// Sequential generate effects for one filled unit (see
    /// module doc for the record/emit audit).
    pub(super) fn generate_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        // Generate sees the same include-expanded text as every other phase
        // (included declarations must reach ABC, not just resolution), and
        // the same multi-error recovery: a direct `generate` call on a
        // broken unit reports every syntax diagnostic, exactly like
        // preprocess/parse1/analyze (`parse_asc_with`).
        let (rc, text) =
            parse_asc_with_expanded(source, Stage::Generate, &self.defines, self.memo())?;
        // `omitTrace` (`!debug && omit-trace-statements`, both reference
        // defaults): bare `trace(...)` calls become empty statements
        // (reference `NodeFactory.callExpression`).
        let mut stripped;
        let program: &asc_frontend::ast::Program = if self.omit_trace_statements && !self.debug {
            stripped = (*rc).clone();
            strip_trace_statements(&mut stripped);
            &stripped
        } else {
            &rc
        };
        // Diagnostic render of the pass-rewritten program; link input is the
        // real ABC emitted below.
        let code = flex_as3::ast::render(&lower_asc_program(program));
        unit.record_frame_metadata(&text);
        unit.generated_text = Some(code);
        finish_generate_with(
            source,
            unit,
            program,
            &text,
            crate::abc_emit::EmitOptions {
                strict: self.strict,
                debug: self.debug,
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
                implements_entry_ordinal: unit.implements_entry_ordinal,
                debug_ops: None,
                debug_file_verbatim: false,
                debug_relative_path: None,
                file_private_ticket: None,
                // Renderer companions: Java document origin (see
                // `renderer_units::record`).
                emit_source_name: unit
                    .context
                    .get("mxml.extra_emit_source")
                    .map(str::to_string),
                embed_css_asset: false,
            },
        )
    }
}
