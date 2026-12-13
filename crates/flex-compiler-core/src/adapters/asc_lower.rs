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

/// Whether an embed asset is a PBJ (Shader) asset — mirrors the
/// `flex-as3` embed parse2 detection (`mimeType=application/x-pbj`,
/// or a `.pbj` source with no mimeType).
fn is_pbj_asset(asset: &flex_as3::embed::EmbedAsset) -> bool {
    let mime = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.as_str());
    match mime {
        Some(mime) => mime.eq_ignore_ascii_case("application/x-pbj"),
        None => asset
            .source
            .rsplit('.')
            .next()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pbj")),
    }
}

/// Record the `[Embed]` extension's outputs on the unit: each embed's
/// synthetic class is a dependency (the reference links the generated
/// asset class from the document), and the generated asset sources are
/// kept for the prelink to compile.
fn record_embeds(unit: &mut CompilationUnit, embed: &flex_as3::embed::EmbedExtension) {
    for asset in &embed.assets {
        // `systemFont` embeds stage only once the installed face
        // resolves to a file (see `embed_source::resolve_system_font`).
        if super::embed_source::system_font_family(asset).is_some() {
            let Some(path) = super::embed_source::resolve_system_font(asset) else {
                continue;
            };
            unit.add_dependency(asset.asset_class.clone());
            unit.embeds.push(crate::UnitEmbed {
                class_name: asset.asset_class.clone(),
                args: super::embed_source::system_font_args(asset, &path),
            });
            continue;
        }
        unit.add_dependency(asset.asset_class.clone());
        // PBJ additionalAssets sibling: the ByteArray subclass
        // produced in the same transcode is also a dependency of
        // the embedding unit (Shader+ByteArray pair only; nested
        // Movie data classes do not propagate an edge upward).
        if is_pbj_asset(asset) {
            unit.add_dependency(format!("{}ByteArray", asset.asset_class));
        }
        unit.embeds.push(crate::UnitEmbed {
            class_name: asset.asset_class.clone(),
            args: asset.embed_map.clone(),
        });
    }
    for (qname, code) in &embed.generated {
        if super::embed_source::is_unresolved_system_font(embed, qname) {
            continue;
        }
        if !unit.embed_classes.iter().any(|(name, _)| name == qname) {
            // Default-package asset classes come out as a bare `{` block;
            // the source needs the `package` keyword to declare the class.
            let code = match code.strip_prefix('{') {
                Some(rest) => format!("package {{{rest}"),
                None => code.clone(),
            };
            // Transcoders that bake file content into the generated
            // source (`XMLTranscoder`, `MovieTranscoder` whole-SWF)
            // replace the generic carrier here, beside the file.
            let code = super::embed_source::special_embed_source(unit, embed, qname, &code)
                .unwrap_or(code);
            unit.embed_classes.push((qname.clone(), code));
        }
    }
}

/// Record the `[Bindable]` machinery's link dependency: generated
/// wrappers reference `mx.events.PropertyChangeEvent`, which the
/// reference joint compile pulls from the framework library when
/// any class carries bindable codegen (mirrors `record_embeds`).
fn record_bindable_dependency(
    unit: &mut CompilationUnit,
    bindable: &flex_as3::binding::BindableExtension,
) {
    // Only generated setters reference PCE; a class-level-only
    // class with zero accessors generates no such reference.
    let active = bindable
        .plan
        .values()
        .any(|info| info.accessors.iter().any(|a| !a.user_managed));
    if active {
        unit.add_dependency("mx.events.PropertyChangeEvent".into());
    }
}

/// Record the `[Managed]` machinery's link dependencies: generated
/// wrappers reference `mx.data.utils.Managed`, `mx.utils.UIDUtil`,
/// `mx.events.PropertyChangeEvent`, and the class implements
/// `mx.data.IManaged` (mirrors `record_bindable_dependency`).
fn record_managed_dependency(
    unit: &mut CompilationUnit,
    managed: &flex_as3::managed::ManagedExtension,
) {
    if managed.plan.is_empty() {
        return;
    }
    for dep in [
        "mx.data.IManaged",
        "mx.data.utils.Managed",
        "mx.events.PropertyChangeEvent",
        "mx.utils.UIDUtil",
    ] {
        unit.add_dependency(dep.into());
    }
}

/// Drop synthetic `[Embed]` asset classes from the patched tree before
/// ABC emission: the rewrite merges them so later passes can see them,
/// but Java compiles each generated asset source as its own unit (the
/// prelink loop over `unit.embed_classes`), so the host unit's ABC must
/// not also define them. Classes the user wrote are never stripped.
fn strip_embed_classes(
    patched: &mut asc_frontend::ast::Program,
    original: &asc_frontend::ast::Program,
    unit: &CompilationUnit,
) {
    if unit.embed_classes.is_empty() {
        return;
    }
    let generated: std::collections::HashSet<&str> = unit
        .embed_classes
        .iter()
        .map(|(qname, _)| qname.as_str())
        .collect();
    let user: std::collections::HashSet<String> = class_qnames(original).into_iter().collect();
    let strip = |qname: &str| generated.contains(qname) && !user.contains(qname);
    for package in &mut patched.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        package.items.retain(|item| match item {
            asc_frontend::ast::PackageItem::Stmt(stmt) => match stmt.as_ref() {
                asc_frontend::ast::Stmt::Class(c) => !strip(&qualified(pkg, &c.name)),
                _ => true,
            },
            asc_frontend::ast::PackageItem::Import(_) => true,
        });
    }
    patched.statements.retain(|stmt| match stmt {
        asc_frontend::ast::Stmt::Class(c) => !strip(&c.name),
        _ => true,
    });
}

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

/// Shared `generate` tail with explicit emission options (the
/// `-compiler.debug` / `keep-as3-metadata` slice). Runs all eight
/// `flex-as3` extension passes over the really-lowered program, mirrors
/// the rewrites (real method bodies) onto a cloned real tree, then emits
/// ABC bytes from the patched tree into the unit. Every adapter ends
/// here, so all link input is genuine ABC, never UTF-8 renders.
/// `program_text` is the exact source the program parsed from (the
/// parser drops `[...]` blocks, so the passes re-collect metadata from
/// it).
pub(super) fn finish_generate_with(
    source: &Source,
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    program_text: &str,
    mut opts: crate::abc_emit::EmitOptions,
) -> Result<(), CompileError> {
    // Implicit-`iinit` debug position: the 1-based line past the last
    // source line (scanner EOF line of the parsed text).
    if opts.source_eof_line.is_none() {
        opts.source_eof_line =
            Some(u32::try_from(program_text.matches('\n').count() + 1).unwrap_or(u32::MAX));
    }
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
    record_embeds(unit, &state.embed);
    // HostComponent-injected `hostComponent` vars reference the host
    // type only through generated code (mirrors `record_embeds`).
    for (_, _, ty) in &state.host.injected {
        unit.add_dependency(ty.clone());
    }
    // Forward-reference census (mirrors the joint-compile name walk): the
    // driver reads this unit's references to mark other units' classes as
    // placeholders before their `generate` runs.
    unit.defined_classes = abc::emitter::refs::defined_classes(program);
    unit.referenced_names = abc::emitter::refs::referenced_names(program);
    unit.class_census = abc::emitter::class_census(program);
    record_bindable_dependency(unit, &state.bindable);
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
        unit.add_dependency_kinded("flash.events.IEventDispatcher".into(), "i");
    }
    record_managed_dependency(unit, &state.managed);
    let placeholders: std::collections::HashSet<String> =
        unit.placeholders.iter().cloned().collect();
    let external_classes = unit.external_classes.clone();
    let mut patched = program.clone();
    rewrite_program(&mut patched, &lowered, &flex_as3::plans_of(&state))
        .map_err(|message| fail(source, Stage::Generate, message))?;
    strip_embed_classes(&mut patched, program, unit);
    super::gen_imports::strip_system_manager_function_imports(source, &mut patched);
    opts.interface_first_dep = unit.interface_first_dep;
    let bytes = crate::abc_emit::emit_program_abc_with_placeholders_opts(
        &patched,
        placeholders,
        &opts,
        Some(&source.name),
        &external_classes,
    )
    .map_err(|message| fail(source, Stage::Generate, message))?;
    unit.context.set("abc.bytes", bytes.len().to_string());
    unit.bytes = Some(bytes);
    Ok(())
}
