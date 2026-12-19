//! Shared `generate` tail over the `flex-as3` lowering: record
//! phase (`prepare_finish`), ABC emission (`emit_prepared`),
//! and the serial wrapper (`finish_generate_with`). The
//! lowering itself lives in `flex_as3::asc_lower` (FLEX-289).

use super::fail;
use crate::{CompilationUnit, CompileError, Source, Stage};

mod collect;

pub use flex_resolve::prepared::PreparedGenerate;
pub use flex_resolve::records::GenerateRecords;

/// Record phase of the shared `generate` tail (see
/// `finish_generate_with`): extension passes over the lowered
/// program, record deltas collected against the unit snapshot,
/// patched tree built. Reads no driver-filled field.
pub(super) fn prepare_finish(
    source: &Source,
    unit: &CompilationUnit,
    program: &asc_frontend::ast::Program,
    program_text: &str,
    source_eof_line: Option<u32>,
) -> Result<PreparedGenerate, CompileError> {
    let source_eof_line = source_eof_line.unwrap_or_else(|| {
        u32::try_from(program_text.matches('\n').count() + 1).unwrap_or(u32::MAX)
    });
    let mut lowered = flex_as3::asc_lower::lower_full(program, program_text);
    let types = flex_as3::asc_lower::external_chains::augmented_types(&lowered);
    let (state, diags) = flex_as3::run_all_phases(&mut lowered, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == flex_as3::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if !errors.is_empty() {
        return Err(fail(source, Stage::Generate, errors.join("; ")));
    }
    let mut records = flex_resolve::records::GenerateRecords::default();
    collect::collect_embed_records(unit, &state.embed, &mut records);
    // HostComponent-injected `hostComponent` vars reference the host
    // type only through generated code (mirrors `record_embeds`).
    for (_, _, ty) in &state.host.injected {
        records.dep(ty);
    }
    // Forward-reference census (mirrors the joint-compile name walk).
    records.defined_classes = abc::emitter::refs::defined_classes(program);
    records.referenced_names = abc::emitter::refs::referenced_names(program);
    records.implements_interfaces = crate::implements::implements_interfaces(program);
    records.class_census = abc::emitter::class_census(program);
    // `[Bindable]` machinery dep (`mx.events.PropertyChangeEvent`):
    // only generated setters reference it.
    let bindable_active = state
        .bindable
        .plan
        .values()
        .any(|info| info.accessors.iter().any(|a| !a.user_managed));
    if bindable_active {
        records.dep("mx.events.PropertyChangeEvent");
    }
    for name in crate::codegen::watcher_dependency_names(
        &unit.defs.definitions().collect::<Vec<_>>(),
        program_text,
    ) {
        records.dep_kinded(&name, "e");
    }
    // Java's ASC graph records an `IEventDispatcher` inheritance edge
    // for bindable classes whose shallow implements check fails, even
    // when reflection already sees it flattened and no trait is
    // emitted (see `BindableInfo::pres_iedispatcher`); record it as an
    // `i`-kind dep for report pres synthesis (ABC traits unchanged).
    if state
        .bindable
        .plan
        .values()
        .any(|info| info.pres_iedispatcher)
    {
        records.dep_kinded("flash.events.IEventDispatcher", "i");
    }
    if !state.managed.plan.is_empty() {
        for dep in [
            "mx.data.IManaged",
            "mx.data.utils.Managed",
            "mx.events.PropertyChangeEvent",
            "mx.utils.UIDUtil",
        ] {
            records.dep(dep);
        }
    }
    let mut patched = program.clone();
    flex_as3::asc_lower::rewrite_program(&mut patched, &lowered, &flex_as3::plans_of(&state))
        .map_err(|message| fail(source, Stage::Generate, message))?;
    let generated: std::collections::HashSet<String> = unit
        .assets
        .embed_classes
        .iter()
        .chain(records.embed_classes.iter())
        .map(|c| c.qname.dotted().to_string())
        .collect();
    flex_resolve::records::strip_embed_classes(&mut patched, program, &generated);
    super::gen_imports::strip_system_manager_function_imports(source, &mut patched);
    Ok(PreparedGenerate {
        patched,
        records,
        source_eof_line,
        debug_line_map: None,
        payload: None,
        probes: Vec::new(),
    })
}

/// Emit phase of the shared `generate` tail: reads the unit's
/// driver-filled fields (records already applied) and emits ABC.
pub(super) fn emit_prepared(
    source: &Source,
    unit: &mut CompilationUnit,
    prepared: &PreparedGenerate,
    mut opts: crate::abc_emit::EmitOptions,
) -> Result<(), CompileError> {
    if opts.source_eof_line.is_none() {
        opts.source_eof_line = Some(prepared.source_eof_line);
    }
    let placeholders: std::collections::HashSet<String> = unit
        .deps
        .placeholders
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let external_classes = unit.external_classes.clone();
    opts.interface_first_dep = unit.deps.interface_first_dep;
    opts.file_private_rank = unit.file_private_rank;
    opts.debug_ops = Some(opts.debug && source.is_debuggable);
    opts.debug_file_verbatim = source.debug_file_verbatim;
    opts.embed_css_asset = source.generated_kind == crate::GeneratedKind::CssEmbedAsset;
    opts.debug_relative_path.clone_from(&source.relative_path);
    opts.implements_entry_ordinal = unit.deps.implements_entry_ordinal;
    let bytes = crate::abc_emit::emit_program_abc_with_placeholders_opts(
        &prepared.patched,
        placeholders,
        &opts,
        Some(opts.emit_source_name.as_deref().unwrap_or(&source.name)),
        &external_classes,
    )
    .map_err(|message| fail(source, Stage::Generate, message))?;
    unit.context.set("abc.bytes", bytes.len().to_string());
    unit.generated.set_bytes(bytes);
    Ok(())
}

/// Shared `generate` tail with explicit emission options (the
/// `-compiler.debug` / `keep-as3-metadata` slice): prepare
/// (record deltas + patched tree), apply records, emit ABC.
/// Every adapter ends here, so all link input is genuine ABC.
pub(super) fn finish_generate_with(
    source: &Source,
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    program_text: &str,
    opts: crate::abc_emit::EmitOptions,
) -> Result<(), CompileError> {
    let prepared = prepare_finish(source, unit, program, program_text, opts.source_eof_line)?;
    prepared.apply_records(unit);
    emit_prepared(source, unit, &prepared, opts)
}
