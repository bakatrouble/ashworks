//! asc-frontend AST → real ABC bytes via the `abc` emitter.
//!
//! Java counterpart: the `macromedia.asc.embedding.avmplus.*Builder` chain
//! driving `ActionBlockEmitter` into `macromedia.abc.Encoder`. Here the
//! [`abc`] crate owns that backend; this module is the thin call boundary so
//! every adapter (`asc`, `mxml`, `css`) feeds generated code through one path.
//!
//! On success [`CompilationUnit::bytes`](crate::CompilationUnit::bytes)
//! carries a complete ABC image (`minor 16 / major 46`); on failure the
//! caller maps the message onto [`crate::Stage::Generate`]. There is no
//! UTF-8 fallback: a unit that cannot emit is a compile error, not a
//! placeholder.
//!
//! Base-class chains (`PlayerglobalChains`): the reference script-init and
//! `cinit`/`iinit` dances walk the full compiled-library ancestry (`Object`
//! through the direct base), so the emitter needs those links. They come
//! from the `playerglobal.swc` the compile targets (resolved from
//! `PLAYERGLOBAL_HOME` / `FLEX_HOME`, cached per process); without them
//! emission falls back to the same-file walk exactly as before.

use ash_asc_parser::ast::Program;

/// Bytecode-emission knobs mirroring the Flex `As3Configuration`
/// slice `BytecodeEmitter` reads (`debug` for `Debug*` info and the
/// `MetaDataEvaluator` go-to-definition entries;
/// `keep-as3-metadata` naming `Embed` for the `keepEmbed` gate).
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent BytecodeEmitter knobs mirroring As3Configuration flags; interface_first_dep is consumed by the emitter setter pending the bigsink script-init slice"
)]
pub struct EmitOptions {
    /// `-compiler.strict` (reference default on): with strict off,
    /// member references stay unresolved and take scope-set
    /// `Multiname` operands in the emitter (see
    /// `ash_abc_emit::Emitter::set_strict`); manual `Default` keeps `true`.
    pub strict: bool,
    /// `-compiler.debug`: keep method/parameter debug names and
    /// synthesize `__go_to_definition_help` metadata entries.
    pub debug: bool,
    /// `-compiler.keep-as3-metadata` names `Embed`: keep `[Embed]`
    /// trait metadata instead of stripping it.
    pub keep_embed_metadata: bool,
    /// AST-built MXML document class: namespace-variable loads use
    /// `Namespace(pkg)`-kind QNames (see the emitter knob), the
    /// shared-`NodeFactory` `arguments` stickiness of programmatic
    /// generation applies (see the emitter's sticky-arguments
    /// pre-pass), and
    /// synthesized go-to-definition entries record position 0 (the
    /// reference builds these units as ASTs by default —
    /// `generateAbstractSyntaxTree` defaults true,
    /// `CompilerConfiguration.java:3132`; `ImplementationCompiler`
    /// `generateImplementationAST`, `ImplementationCompiler.java:198-219`
    /// — whose `NodeFactory` definitions carry position 0).
    /// `-keep-generated-actionscript` forces AST generation off
    /// (`CompilerConfiguration.java:1063-1072`); callers then leave
    /// this `false` and the unit compiles from generated text
    /// (`ImplementationCompiler.java:222-225`), taking the plain-.as
    /// `Package(pkg)` kind like a parsed source unit.
    pub mxml_document: bool,
    /// Generated-line → original-line map for `DebugLine`/`DebugLocal`
    /// (MXML units; `None` = identity).
    pub debug_line_map: Option<Vec<Option<u32>>>,
    /// 1-based line past the last source line (implicit-`iinit` position).
    pub source_eof_line: Option<u32>,
    /// This unit is the driver-marked first interface dependency
    /// (`CompilationUnit::interface_first_dep`); plumbed to the
    /// emitter's `set_interface_first_dep` for the script-init
    /// interface dance.
    pub interface_first_dep: bool,
    /// Ordinal of the interface defined by this unit within a multi-entry
    /// `implements` declaration: 0 for a first/only entry, 1+ for later
    /// entries. Driver-derived (`CompilationUnit::implements_entry_ordinal`);
    /// the abc emitter consumes it for the script-init publish shape.
    pub implements_entry_ordinal: usize,
    /// Per-source debuggable override for debug ops
    /// (`debug && source.is_debuggable`); `None` falls back to
    /// `debug`. Metadata `__go_to_definition_help` stays governed
    /// by `debug` alone (Java keeps pos entries on
    /// non-debuggable generated units).
    pub debug_ops: Option<bool>,
    /// Synthesized go-to-definition entries carry a leading `file=`
    /// item (the reference `addGoToDefinitionHelpFile` flag,
    /// `MetaDataEvaluator.java:35,859-864`); the Flex driver passes
    /// `!optimize` (`As3Compiler.java:678-679`).
    pub go_to_file: bool,
    /// Emit the `DebugFile` name verbatim (generated loader/factory
    /// sources keep their bare TextFile name; root/sourcepath
    /// sources get the plain absolutized source path).
    pub debug_file_verbatim: bool,
    /// `Source.getRelativePath()` slice (`com/dir` for
    /// sourcepath-nested files). Recorded and hashed with the unit,
    /// but it no longer reshapes the `DebugFile` operand (plain
    /// absolutized path; see `abc`'s `build_debug_file_name`).
    pub debug_relative_path: Option<String>,
    /// File-private namespace rank for the unit being emitted
    /// (`CompilationUnit::file_private_rank`), used verbatim in its
    /// `<basename>$<rank>` private namespace name.
    pub file_private_rank: Option<u32>,
    /// Emitter source name overriding the unit source (CSS
    /// StyleModule: the delegate ASC unit compiles the generated
    /// `<stem>-generated.as` TextFile, `CssCompiler.java:471-527`,
    /// so the file-private namespace — and, under `-debug`, the
    /// `DebugFile` name — carry that basename).
    pub emit_source_name: Option<String>,
    /// This unit is a generated CSS embed asset carrier (source
    /// creation-site kind): its placeholder class publishes via a
    /// plain QName self-lookup (see `Emitter::set_embed_css_asset`).
    pub embed_css_asset: bool,
    /// `compiler.omit-trace-statements` (`CompilerConfiguration.java:
    /// 1444-1457`, default true): combined with `debug` at emission
    /// (`ContextStatics.java:48` field `omitTrace`).
    pub omit_trace_statements: bool,
    /// XFL publish `OmitTraceActions=1` authored (timeline
    /// generation only): strip bare statement `trace(...)`
    /// calls only where no same-named binding can shadow the
    /// global builtin (see `trace_omit`); emission then runs
    /// with the name-based omission off so preserved calls
    /// survive. Unauthored compiles keep today's behavior.
    pub omit_trace_authored: bool,
}

/// Semantics facts (imports + class index + namespaces) for the
/// exact program being emitted, from a fresh collection over it
/// (R5; namespaces): the emitter's import,
/// same-file class and namespace side tables build from these
/// instead of re-scanning the AST. Collection only — no
/// catalog, so no cross-unit lookups (the emitter's tables are
/// syntactic); the file label is unused by the single-program
/// consumer.
fn lowering_facts_for(program: &Program) -> ash_asc_semantics::typed::Lowering {
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source("", program);
    resolver.lowering(None, None)
}

/// Name censuses for a program, from one fresh semantics
/// collection over it (class census; defined/
/// referenced censuses): packaged definitions, the referenced-name
/// set, and the cross-unit class census rows — replacing the
/// former AST-walk censuses in `abc-emit`'s `refs` module.
#[derive(Clone, Debug, Default)]
pub struct ProgramCensuses {
    pub defined_classes: Vec<ash_ids::QName>,
    pub referenced_names: std::collections::HashSet<ash_ids::QName>,
    pub class_census: Vec<ash_abc_emit::emitter::ClassCensus>,
}

/// [`ProgramCensuses`] for a program from its semantics facts.
#[must_use]
pub fn program_censuses_from_program(program: &Program, source_name: &str) -> ProgramCensuses {
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source(source_name, program);
    let lowering = resolver.lowering(None, None);
    ProgramCensuses {
        defined_classes: ash_abc_emit::emitter::defined_classes_from_facts(&lowering.classes),
        referenced_names: lowering.referenced.iter().copied().collect(),
        class_census: ash_abc_emit::emitter::class_census_from_facts(&lowering.classes),
    }
}

impl Default for EmitOptions {
    fn default() -> Self {
        Self {
            strict: true,
            debug: false,
            keep_embed_metadata: false,
            mxml_document: false,
            debug_line_map: None,
            source_eof_line: None,
            interface_first_dep: false,
            implements_entry_ordinal: 0,
            debug_ops: None,
            go_to_file: false,
            debug_file_verbatim: false,
            debug_relative_path: None,
            file_private_rank: None,
            emit_source_name: None,
            embed_css_asset: false,
            omit_trace_statements: true,
            omit_trace_authored: false,
        }
    }
}

/// Emit one ABC image for an already-parsed program, with the
/// process-wide playerglobal chains when they resolve.
pub fn emit_program_abc(program: &Program) -> Result<Vec<u8>, String> {
    let chains = playerglobal_chains();
    emit_program_abc_with(
        program,
        chains.map(|c| c as &dyn ash_abc_emit::emitter::ClassChainSource),
    )
}

/// Emit one ABC image with an explicit chain source (`None` keeps the
/// same-file fallback) and default [`EmitOptions`].
pub fn emit_program_abc_with(
    program: &Program,
    chains: Option<&dyn ash_abc_emit::emitter::ClassChainSource>,
) -> Result<Vec<u8>, String> {
    emit_program_abc_with_opts(program, chains, &EmitOptions::default())
}

/// Emit with explicit chain source and [`EmitOptions`].
///
/// `[Embed]` metadata is stripped at trait attach because it can
/// leak system paths, unless `-compiler.keep-as3-metadata` names
/// `Embed` ([`EmitOptions::keep_embed_metadata`]). Every other
/// annotation survives to the unit; filtering happens later in
/// the merge.
pub fn emit_program_abc_with_opts(
    program: &Program,
    chains: Option<&dyn ash_abc_emit::emitter::ClassChainSource>,
    opts: &EmitOptions,
) -> Result<Vec<u8>, String> {
    // Number nodes at the emit boundary: ident facts
    // key by NodeId, so synthesized trees must carry the same ids
    // the semantics collection assigned its clone. Idempotent on
    // parsed trees; emission otherwise ignores ids.
    let mut numbered = program.clone();
    ash_asc_parser::visit::number_nodes(&mut numbered);
    let program = &numbered;
    let mut emitter = ash_abc_emit::Emitter::new();
    emitter.set_strict(opts.strict);
    emitter.set_strip_embed_metadata(!opts.keep_embed_metadata);
    emitter.set_debug(opts.debug);
    emitter.set_interface_first_dep(opts.interface_first_dep);
    emitter.set_implements_entry_ordinal(opts.implements_entry_ordinal);
    emitter.set_ns_var_kind_namespace(opts.mxml_document);
    emitter.set_go_to_pos_zero(opts.mxml_document);
    emitter.set_programmatic_generation(opts.mxml_document);
    emitter.set_go_to_file(opts.go_to_file);
    emitter.set_debug_ops(opts.debug_ops.unwrap_or(opts.debug));
    emitter.set_debug_file_verbatim(opts.debug_file_verbatim);
    emitter.set_debug_relative_path(opts.debug_relative_path.clone());
    emitter.set_omit_trace(opts.omit_trace_statements && !opts.debug);
    emitter.set_debug_line_map(opts.debug_line_map.clone());
    emitter.set_source_eof_line(opts.source_eof_line);
    emitter.set_file_private_rank(opts.file_private_rank);
    emitter.set_embed_css_asset(opts.embed_css_asset);
    let lowering = lowering_facts_for(program);
    emitter.set_import_facts(lowering.imports);
    emitter.set_class_facts(lowering.classes);
    emitter.set_namespace_facts(lowering.namespaces);
    emitter.set_ident_facts(lowering.ident_uses);
    emitter
        .emit_program_with(program, chains)
        .map_err(|e| e.to_string())?;
    Ok(emitter.finish())
}

/// Emit with the forward-reference placeholder set (see
/// [`ash_abc_emit::Emitter::set_placeholders`]): dotted `pkg.Class` keys whose
/// package slots the reference joint compile left as placeholders.
pub fn emit_program_abc_with_placeholders<S: std::hash::BuildHasher>(
    program: &Program,
    placeholders: std::collections::HashSet<String, S>,
) -> Result<Vec<u8>, String> {
    emit_program_abc_with_placeholders_opts(
        program,
        placeholders,
        &EmitOptions::default(),
        None,
        &std::sync::Arc::default(),
    )
}

/// Emit with placeholders and explicit [`EmitOptions`] (the
/// production `generate` tail; same `BytecodeEmitter` rules as
/// [`emit_program_abc_with_opts`]).
pub fn emit_program_abc_with_placeholders_opts<S: std::hash::BuildHasher>(
    program: &Program,
    placeholders: std::collections::HashSet<String, S>,
    opts: &EmitOptions,
    source_name: Option<&str>,
    external_classes: &std::sync::Arc<ash_abc_emit::emitter::ExternalClasses>,
) -> Result<Vec<u8>, String> {
    // Number nodes at the emit boundary (see
    // `emit_program_abc_with_opts`).
    let mut numbered = program.clone();
    ash_asc_parser::visit::number_nodes(&mut numbered);
    let program = &numbered;
    let chains = playerglobal_chains();
    let mut emitter = ash_abc_emit::Emitter::new();
    emitter.set_strict(opts.strict);
    emitter.set_strip_embed_metadata(!opts.keep_embed_metadata);
    emitter.set_debug(opts.debug);
    emitter.set_interface_first_dep(opts.interface_first_dep);
    emitter.set_implements_entry_ordinal(opts.implements_entry_ordinal);
    emitter.set_ns_var_kind_namespace(opts.mxml_document);
    emitter.set_go_to_pos_zero(opts.mxml_document);
    emitter.set_programmatic_generation(opts.mxml_document);
    emitter.set_go_to_file(opts.go_to_file);
    emitter.set_debug_ops(opts.debug_ops.unwrap_or(opts.debug));
    emitter.set_debug_file_verbatim(opts.debug_file_verbatim);
    emitter.set_debug_relative_path(opts.debug_relative_path.clone());
    emitter.set_omit_trace(opts.omit_trace_statements && !opts.debug);
    emitter.set_debug_line_map(opts.debug_line_map.clone());
    emitter.set_source_eof_line(opts.source_eof_line);
    emitter.set_placeholders(placeholders);
    emitter.set_source_name(source_name.map(str::to_string));
    emitter.set_file_private_rank(opts.file_private_rank);
    emitter.set_embed_css_asset(opts.embed_css_asset);
    emitter.set_external_classes(external_classes.clone());
    let lowering = lowering_facts_for(program);
    emitter.set_import_facts(lowering.imports);
    emitter.set_class_facts(lowering.classes);
    emitter.set_namespace_facts(lowering.namespaces);
    emitter.set_ident_facts(lowering.ident_uses);
    emitter
        .emit_program_with(
            program,
            chains.map(|c| c as &dyn ash_abc_emit::emitter::ClassChainSource),
        )
        .map_err(|e| e.to_string())?;
    Ok(emitter.finish())
}

/// Parse AS3 text (adapter-generated code) and emit one ABC image.
pub fn emit_source_abc(text: &str) -> Result<Vec<u8>, String> {
    let program = ash_asc_parser::parser::parse(text).map_err(|e| e.to_string())?;
    emit_program_abc(&program)
}

/// Tiny ABC for the synthetic `_framework_version` stamp unit (see
/// the flex-prelink crate): a default-package class with no members, so the
/// linker never sees non-ABC bytes from this crate.
pub fn emit_version_stamp_abc() -> Result<Vec<u8>, String> {
    emit_source_abc("package { public class _FrameworkVersion { } }")
}

mod candidates;

pub mod chains;
mod document_timeline;
pub mod timeline;
mod trace_blocks;
mod trace_omit;

pub use candidates::order_player_versions;
pub use chains::{
    PlayerglobalChains, note_flexlib, note_target_player, playerglobal_ancestors,
    playerglobal_chains,
};
pub use document_timeline::{InstanceSlot, emit_document_timeline_class};
pub use timeline::{FrameScript, emit_timeline_class};
