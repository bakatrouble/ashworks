//! ASC lowering onto the `flex-as3` mini AST plus the shared `generate` tail.

use super::external_chains::augmented_types;
use super::fail;
use crate::{CompilationUnit, CompileError, Source, Stage};

/// Map a driver [`Stage`] onto the `flex-as3` extension phase.
/// Driver-only stages (`Preprocess`, `Postprocess`, resolve steps) need no
/// extension call and map to `None`.
pub(super) fn as3_phase(stage: Stage) -> Option<flex_as3::passes::Phase> {
    use flex_as3::passes::Phase as P;
    match stage {
        Stage::Parse1 => Some(P::Parse1),
        Stage::Parse2 => Some(P::Parse2),
        Stage::Analyze1 => Some(P::Analyze1),
        Stage::Analyze2 => Some(P::Analyze2),
        Stage::Analyze3 => Some(P::Analyze3),
        Stage::Analyze4 => Some(P::Analyze4),
        Stage::Generate => Some(P::Generate),
        _ => None,
    }
}

/// Lower an `asc-frontend` program onto the `flex-as3` mini AST so the real
/// extension passes can run over real declarations.
///
/// Covers packages, top-level classes/interfaces, superclasses, implemented
/// interfaces, package imports, and class-level metadata names. Member bodies
/// stay opaque — [`lower_full`] is the real lowering (members, types,
/// metadata, initializers) the `generate` tail runs on.
#[must_use]
pub fn lower_asc_program(program: &asc_frontend::ast::Program) -> flex_as3::ast::Program {
    use asc_frontend::ast::PackageItem;
    let mut out = flex_as3::ast::Program {
        classes: Vec::new(),
    };
    for pkg in &program.packages {
        let package = pkg.name.clone().unwrap_or_default();
        let imports: Vec<String> = pkg
            .items
            .iter()
            .filter_map(|item| match item {
                PackageItem::Import(import) => Some(import.path.clone()),
                PackageItem::Stmt(_) => None,
            })
            .collect();
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            lower_stmt(stmt, &package, &imports, &mut out);
        }
    }
    for stmt in &program.statements {
        lower_stmt(stmt, "", &[], &mut out);
    }
    out
}

fn lower_stmt(
    stmt: &asc_frontend::ast::Stmt,
    package: &str,
    imports: &[String],
    out: &mut flex_as3::ast::Program,
) {
    use asc_frontend::ast::Stmt;
    match stmt {
        Stmt::Class(class) => {
            let mut def = flex_as3::ast::ClassDef::new(&class.name);
            def.package = package.to_string();
            def.super_class = class
                .base
                .as_ref()
                .map(asc_frontend::ast::TypeExpression::qualified);
            def.interfaces = class
                .interfaces
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            def.metadata = class
                .attrs
                .iter()
                .map(|attr| flex_as3::ast::Metadata::plain(attr))
                .collect();
            out.classes.push(def);
        }
        Stmt::Interface(iface) => {
            let mut def = flex_as3::ast::ClassDef::new(&iface.name);
            def.package = package.to_string();
            def.interfaces = iface
                .bases
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            out.classes.push(def);
        }
        _ => {}
    }
}

/// Real lowering for the `generate` tail: every member with its type,
/// modifiers, re-collected metadata and initializer (the parser drops
/// `[...]` blocks, so the source text goes along for the rescrape).
/// See `flex-as3::lowering::lower_typed`.
#[must_use]
pub fn lower_full(
    program: &asc_frontend::ast::Program,
    source_text: &str,
) -> flex_as3::ast::Program {
    flex_as3::lowering::lower_typed(program, source_text)
}

/// Mirror mini-program rewrites onto a cloned real tree so generated
/// method bodies reach the ABC emitter. `program` is the parsed unit,
/// `mini` the post-pass lowered program, `plans` the finished extension
/// state. Pure tree surgery: untouched members keep their exact nodes.
pub fn rewrite_program(
    program: &mut asc_frontend::ast::Program,
    mini: &flex_as3::ast::Program,
    plans: &flex_as3::rewrite::Plans<'_>,
) -> Result<(), String> {
    flex_as3::rewrite::apply(program, mini, plans).map_err(|err| err.to_string())
}

/// Run the eight real `flex-as3` extension passes for one phase over a
/// lowered program. `Level::Error` diagnostics become the returned `Err`.
pub(super) fn run_as3_extensions(
    phase: flex_as3::passes::Phase,
    program: &mut flex_as3::ast::Program,
) -> Result<(), String> {
    use flex_as3::passes::Extension;
    let mut signature = flex_as3::signature::SignatureExtension::default();
    let mut embed = flex_as3::embed::EmbedExtension::new();
    let mut style = flex_as3::style::StyleExtension::new();
    let mut host = flex_as3::host_component::HostComponentExtension::default();
    let mut skin_part = flex_as3::skin_part::SkinPartExtension::new();
    let mut bindable = flex_as3::binding::BindableExtension::new();
    let mut databinding = flex_as3::databinding::DataBindingExtension::new();
    let mut managed = flex_as3::managed::ManagedExtension::new();
    let mut refs: [&mut dyn Extension; 8] = [
        &mut signature,
        &mut embed,
        &mut style,
        &mut host,
        &mut skin_part,
        &mut bindable,
        &mut databinding,
        &mut managed,
    ];
    let types = augmented_types(program);
    let diags = flex_as3::passes::run_phase(&mut refs, phase, program, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == flex_as3::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub mod records;

fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

fn class_qnames(program: &asc_frontend::ast::Program) -> Vec<String> {
    let mut out = Vec::new();
    for package in &program.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item
                && let asc_frontend::ast::Stmt::Class(c) = stmt.as_ref()
            {
                out.push(qualified(pkg, &c.name));
            }
        }
    }
    for stmt in &program.statements {
        if let asc_frontend::ast::Stmt::Class(c) = stmt {
            out.push(c.name.clone());
        }
    }
    out
}

/// Prepared emission for one unit (slice 6 split): the patched
/// program plus the record-phase deltas. `prepare_finish`
/// computes both without mutating the unit; the driver (or the
/// serial `finish_generate_with` wrapper) applies `records` at
/// the serial recording point, then `emit_prepared` emits ABC
/// from the unit's driver-filled fields.
#[derive(Debug)]
pub struct PreparedGenerate {
    pub(super) patched: asc_frontend::ast::Program,
    pub(super) records: records::GenerateRecords,
    pub(super) source_eof_line: u32,
    /// Debug line remap computed by the adapter prologue
    /// (MXML document units only; `None` elsewhere).
    pub(super) debug_line_map: Option<Vec<Option<u32>>>,
}

impl PreparedGenerate {
    /// Replay the record deltas onto `unit` (see
    /// `records::GenerateRecords::apply`).
    pub(crate) fn apply_records(&self, unit: &mut CompilationUnit) {
        self.records.apply(unit);
    }

    /// Attach clone-diffed prologue mutations (non-Asc adapters).
    pub(crate) fn set_prologue_diff(
        &mut self,
        snapshot: &CompilationUnit,
        clone: &CompilationUnit,
    ) {
        self.records.prologue = Some(records::prologue_diff(snapshot, clone));
    }

    /// Attach the prologue-computed debug line remap (MXML).
    pub(crate) fn set_debug_line_map(&mut self, map: Option<Vec<Option<u32>>>) {
        self.debug_line_map = map;
    }

    /// The prologue-computed debug line remap, if any.
    #[must_use]
    pub fn debug_line_map(&self) -> Option<&Vec<Option<u32>>> {
        self.debug_line_map.as_ref()
    }

    /// Fold the adapter prologue deltas (diagnostic render, frame
    /// metadata) into the records (Asc `generate` prologue).
    pub(crate) fn set_prologue(
        &mut self,
        generated_text: String,
        extra_classes: Vec<String>,
        frame_loader_class: Option<String>,
    ) {
        self.records.generated_text = Some(generated_text);
        self.records.extra_classes = extra_classes;
        self.records.frame_loader_class = frame_loader_class;
    }
}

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
    let mut lowered = lower_full(program, program_text);
    let types = augmented_types(&lowered);
    let (state, diags) = flex_as3::run_all_phases(&mut lowered, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == flex_as3::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if !errors.is_empty() {
        return Err(fail(source, Stage::Generate, errors.join("; ")));
    }
    let mut records = records::GenerateRecords::default();
    records::collect_embed_records(unit, &state.embed, &mut records);
    // HostComponent-injected `hostComponent` vars reference the host
    // type only through generated code (mirrors `record_embeds`).
    for (_, _, ty) in &state.host.injected {
        records.dep(ty.clone());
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
        records.dep("mx.events.PropertyChangeEvent".into());
    }
    for name in crate::codegen::watcher_dependency_names(&unit.definitions, program_text) {
        records.dep_kinded(name, "e");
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
        records.dep_kinded("flash.events.IEventDispatcher".into(), "i");
    }
    if !state.managed.plan.is_empty() {
        for dep in [
            "mx.data.IManaged",
            "mx.data.utils.Managed",
            "mx.events.PropertyChangeEvent",
            "mx.utils.UIDUtil",
        ] {
            records.dep(dep.into());
        }
    }
    let mut patched = program.clone();
    rewrite_program(&mut patched, &lowered, &flex_as3::plans_of(&state))
        .map_err(|message| fail(source, Stage::Generate, message))?;
    let generated: std::collections::HashSet<String> = unit
        .embed_classes
        .iter()
        .chain(records.embed_classes.iter())
        .map(|c| c.qname.clone())
        .collect();
    records::strip_embed_classes(&mut patched, program, &generated);
    super::gen_imports::strip_system_manager_function_imports(source, &mut patched);
    Ok(PreparedGenerate {
        patched,
        records,
        source_eof_line,
        debug_line_map: None,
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
    let placeholders: std::collections::HashSet<String> =
        unit.placeholders.iter().cloned().collect();
    let external_classes = unit.external_classes.clone();
    opts.interface_first_dep = unit.interface_first_dep;
    opts.file_private_ticket = unit.file_private_ticket;
    opts.debug_ops = Some(opts.debug && source.is_debuggable);
    opts.debug_file_verbatim = source.debug_file_verbatim;
    opts.embed_css_asset = source.generated_kind == crate::GeneratedKind::CssEmbedAsset;
    opts.debug_relative_path.clone_from(&source.relative_path);
    opts.implements_entry_ordinal = unit.implements_entry_ordinal;
    let bytes = crate::abc_emit::emit_program_abc_with_placeholders_opts(
        &prepared.patched,
        placeholders,
        &opts,
        Some(opts.emit_source_name.as_deref().unwrap_or(&source.name)),
        &external_classes,
    )
    .map_err(|message| fail(source, Stage::Generate, message))?;
    unit.context.set("abc.bytes", bytes.len().to_string());
    unit.bytes = Some(bytes);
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
