//! FlexMovie frame assembly (extracted from [`super::link::link_movie`]
//! along phase seams): input checks, ABC merge, asset block, frame shells.
//! Helpers only borrow the caller's staged assets, so emitted tags never
//! outlive their source buffers.

use std::collections::HashSet;

use crate::staging::FrameEntry;

use super::frame_abcs::{FrameAbcs, frame_abcs, merge_extra_frames};
use super::frame_claims::{claim_frame_scripts, collect_app_refs, emit_node_ref, frame_seeds};

/// Hard errors first (mirrors `link_with_framework`): a compiled unit
/// redefining a linked framework def, then the `FlexMovie` unresolved loop.
pub(crate) fn check_link_inputs(
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
    externs: &HashSet<String>,
    bootstrap: &flex_linker::FlexBootstrap,
    extra_frames: &[FrameEntry],
) -> Result<(), flex_linker::LinkError> {
    let mut framework_defs: HashSet<String> = HashSet::new();
    for script in framework {
        for def in &script.defs {
            framework_defs.insert(def.clone());
            framework_defs.insert(def.replace(':', "."));
            framework_defs.insert(def.replace('.', ":"));
        }
    }
    for unit in units {
        if flex_linker::is_version_stamp(&unit.name, &unit.definitions) {
            continue;
        }
        for def in &unit.definitions {
            if framework_defs.contains(def.as_str()) {
                return Err(flex_linker::LinkError::DuplicateSymbol(def.clone()));
            }
        }
    }
    let mut effective = externs.clone();
    for class in std::iter::once(&bootstrap.app_class)
        .chain(bootstrap.loader_class.iter())
        .chain(extra_frames.iter().flat_map(|frame| frame.classes.iter()))
    {
        effective.insert(class.clone());
        effective.insert(class.replace(':', "."));
        effective.insert(class.replace('.', ":"));
    }
    let missing =
        flex_linker::link::unresolved_symbols_with_framework(units, framework, None, &effective);
    if let Some(first) = missing.first() {
        return Err(flex_linker::LinkError::UndefinedSymbol(first.clone()));
    }
    Ok(())
}

/// App-frame plus per-extra-frame ABCs with frame-class assignment:
/// scripts defining `-frames.frame` classes move off the app frame onto
/// their frames (reference `configFrameInfoList` export). Unit-defined
/// classes always stay on frame 1. Returns the app-frame bytes plus one
/// entry per extra frame (`None` = nothing new, no `DoABC`).
/// `(loader-frame ABCs, app-frame ABCs, extra-frame ABCs)` from
/// [`merge_frame_abcs`].
type FrameMerge = (Option<FrameAbcs>, FrameAbcs, Vec<Option<FrameAbcs>>);

#[allow(
    clippy::too_many_arguments,
    reason = "frame-merge context (units, framework, frames, reachable, debug, loader, RSL, keep set) threads through one call"
)]
pub(crate) fn merge_frame_abcs(
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
    extra_frames: &[FrameEntry],
    reachable: &HashSet<String>,
    debug: bool,
    optimize: bool,
    loader_class: Option<&str>,
    rsl_abc: Option<&[u8]>,
    user_keep_metadata: &[String],
) -> FrameMerge {
    // PostLink keep set for the whole movie (`PostLink.run(Movie)`):
    // user `-compiler.keep-as3-metadata` names unioned with every
    // linked library's catalog keep list — never the defaults
    // unconditionally (a pure-AS3 movie with no linked framework
    // script strips all metadata, like the reference).
    let keep_metadata = flex_linker::movie_keep_metadata(user_keep_metadata, framework);
    // Frame export order (reference `DependencyWalker.traverse` visit
    // order, `flex_linker::emission_order`): loader frame seeded from
    // the loader class, app frame from root defs + extra classes,
    // sharing visited state. Unreached nodes keep the previous driver
    // order as a tail-append, so the emitted inventory never shrinks.
    let (loader_scripts, loader_units) = match loader_class {
        Some(loader) => flex_linker::loader_frame_claims(units, framework, loader),
        None => (Vec::new(), Vec::new()),
    };
    let loader_set: HashSet<usize> = loader_scripts.iter().copied().collect();
    let skip_names: HashSet<String> = loader_units
        .iter()
        .map(|&index| units[index].name.clone())
        .collect();
    let (claimed, claimed_set) = claim_frame_scripts(framework, extra_frames, loader_set);
    let unit_stub = flex_linker::minimal_abc_bytes();
    let node_ref = |node: flex_linker::EmitNode| emit_node_ref(units, framework, &unit_stub, node);
    let (loader_seeds, app_seeds) = frame_seeds(
        units,
        framework,
        loader_class,
        &loader_scripts,
        &loader_units,
    );
    let (loader_order, app_order) =
        flex_linker::emission_order(units, framework, &loader_seeds, &app_seeds);
    let mut emitted: HashSet<flex_linker::EmitNode> = HashSet::new();
    let mut app_refs: Vec<(String, &[u8])> = Vec::new();
    for node in &app_order {
        let keep = match node {
            flex_linker::EmitNode::Unit(index) => {
                reachable.contains(&units[*index].name) && !skip_names.contains(&units[*index].name)
            }
            flex_linker::EmitNode::Framework(index) => !claimed_set.contains(index),
        };
        if keep && emitted.insert(*node) {
            app_refs.push(node_ref(*node));
        }
    }
    for node in collect_app_refs(units, framework, reachable, &claimed_set, &skip_names) {
        if emitted.insert(node) {
            app_refs.push(node_ref(node));
        }
    }
    let frame_base = if loader_class.is_some() { 3 } else { 2 };
    let extra_out = merge_extra_frames(
        framework,
        &claimed,
        debug,
        optimize,
        frame_base,
        &keep_metadata,
    );
    let loader_out = loader_class.map(|_| {
        let loader_unit_set: HashSet<usize> = loader_units.iter().copied().collect();
        let loader_script_set: HashSet<usize> = loader_scripts.iter().copied().collect();
        let mut refs: Vec<(String, &[u8])> = Vec::new();
        let mut emitted_loader: HashSet<flex_linker::EmitNode> = HashSet::new();
        for node in &loader_order {
            let keep = match node {
                flex_linker::EmitNode::Unit(index) => loader_unit_set.contains(index),
                flex_linker::EmitNode::Framework(index) => loader_script_set.contains(index),
            };
            if keep && emitted_loader.insert(*node) {
                refs.push(node_ref(*node));
            }
        }
        for &index in &loader_units {
            let node = flex_linker::EmitNode::Unit(index);
            if emitted_loader.insert(node) {
                refs.push(node_ref(node));
            }
        }
        for &index in &loader_scripts {
            let node = flex_linker::EmitNode::Framework(index);
            if emitted_loader.insert(node) {
                refs.push(node_ref(node));
            }
        }
        let mut out = frame_abcs(
            refs,
            debug,
            optimize,
            &flex_linker::frame_abc_name(0),
            &keep_metadata,
        );
        if let Some(rsl) = rsl_abc {
            out.data = flex_linker::append_pool_strings(&out.data, rsl);
        }
        out
    });
    // App frame index: 1 with a loader frame ahead of it, else 0
    // (`flex2/tools/PostLink.java:123` naming rule).
    let app_name = flex_linker::frame_abc_name(usize::from(loader_class.is_some()));
    (
        loader_out,
        frame_abcs(app_refs, debug, optimize, &app_name, &keep_metadata),
        extra_out,
    )
}

/// Staged asset block outputs: frame defines/fonts plus the app-frame
/// `SymbolClass`/export bindings in reference order. Borrows the
/// caller's staged assets (tags borrow their payloads).
pub(crate) struct AssetBlock<'a> {
    pub defines: Vec<swf::Tag<'a>>,
    pub fonts: Vec<swf::Tag<'a>>,
    pub asset_symbols: Vec<flex_linker::movie::FlexSymbol>,
    pub asset_exports: Vec<flex_linker::movie::FlexExport>,
    /// Pre-staged XFL `defs()` tags for the app frame (empty on
    /// non-XFL paths).
    pub defs_tags: Vec<swf::Tag<'a>>,
}

/// Asset block from the linked closure (`SwcLibrary` asset flow at link
/// fidelity — see `stage_movie_assets`): cursor closures first, then
/// binary payloads, through the shared content-dedup pipeline. Empty
/// for asset-less targets (layouts unchanged) and hermetic runs.
pub(crate) fn prepare_asset_block<'a>(
    prepared: &'a [flex_linker::PreparedAsset],
    staged_assets: &'a [flex_linker::EmbedAsset],
    font_names: &'a [String],
    bootstrap: &flex_linker::FlexBootstrap,
) -> Result<AssetBlock<'a>, flex_linker::LinkError> {
    let mut temp_tags = Vec::new();
    let mut bindings = Vec::new();
    let mut export_list = Vec::new();
    let mut grids = Vec::new();
    let mut licenses = Vec::new();
    let mut extra_symbols: Vec<(u16, String, usize)> = Vec::new();
    let mut next_id: u16 = 1;
    flex_linker::emit_asset_tags(
        prepared,
        staged_assets,
        font_names,
        &mut temp_tags,
        &mut bindings,
        &mut export_list,
        &mut grids,
        &mut licenses,
        &mut extra_symbols,
        &mut next_id,
    )?;
    // Additional symbol classes (FXG text wrappers) join the bindings
    // before finalization so the dedup walk rewrites their ids too;
    // names append in the same order below.
    for (id, _name, asset_index) in &extra_symbols {
        bindings.push((*id, Some(*asset_index)));
    }
    // Assets stage on the app frame: index 1 with a loader frame, else 0
    // (same `flex2/tools/PostLink.java:123` rule; error context only).
    let asset_frame_tag =
        flex_linker::frame_abc_name(usize::from(bootstrap.loader_class.is_some()));
    let exempt_tops = flex_linker::fxg_top_ids(&bindings, prepared);
    let (defines, fonts) = flex_linker::finalize_asset_tags(
        &temp_tags,
        &mut bindings,
        &mut export_list,
        grids,
        licenses,
        &exempt_tops,
        &asset_frame_tag,
    )?;
    // Exports are name-keyed (`Frame.exportDefs`): staged-twice symbols export once.
    let mut seen_exports: HashSet<String> = HashSet::new();
    export_list.retain(|(_, name)| seen_exports.insert(name.clone()));
    // `bindings` is pushed once per asset in asset order, so slot ==
    // asset index lines up (same invariant as `link_flex_movie`);
    // additional symbol classes (FXG text wrappers) append after the
    // main entries in both parallel tables.
    let mut dotted: Vec<String> = staged_assets
        .iter()
        .map(|asset| flex_linker::format_symbol_class_name(&asset.class_name))
        .collect();
    for (_id, name, _asset_index) in extra_symbols {
        dotted.push(flex_linker::format_symbol_class_name(&name));
    }
    let mut asset_symbols = Vec::new();
    for &slot in &flex_linker::symbol_class_order(&dotted) {
        asset_symbols.push(flex_linker::movie::FlexSymbol {
            id: bindings[slot].0,
            class_name: dotted[slot].clone(),
        });
    }
    // Staged-twice symbols bind once in `SymbolClass` too.
    let mut seen_symbols: HashSet<(u16, String)> = HashSet::new();
    asset_symbols.retain(|symbol| seen_symbols.insert((symbol.id, symbol.class_name.clone())));
    let asset_exports: Vec<flex_linker::movie::FlexExport> = export_list
        .into_iter()
        .map(|(id, name)| flex_linker::movie::FlexExport { id, name })
        .collect();
    Ok(AssetBlock {
        defines,
        fonts,
        asset_symbols,
        asset_exports,
        defs_tags: Vec::new(),
    })
}

/// Build the loader/app frames plus extra `-frames.frame` shells after
/// the app frame (reference appends `configFrameInfoList` after the
/// prelink frames; classes resolve above like frame classes, ABC
/// placement is still open — see module docs).
pub(crate) fn build_frames<'a>(
    bootstrap: &flex_linker::FlexBootstrap,
    app_label: String,
    loader_abc: FrameAbcs,
    merged: FrameAbcs,
    assets: AssetBlock<'a>,
    extra_frames: &[FrameEntry],
    extra_abcs: &[Option<FrameAbcs>],
) -> (Vec<flex_linker::movie::FlexFrame<'a>>, String) {
    let AssetBlock {
        mut defines,
        fonts,
        asset_symbols,
        asset_exports,
        defs_tags,
    } = assets;
    // XFL `defs()` tags join the app frame before its ABCs (Java
    // `MovieEncoder` references phase). Non-XFL paths pass an empty
    // vector, so frame bytes are unchanged.
    defines.extend(defs_tags);
    let mut frames = Vec::new();
    let top_level_class = if let Some(loader) = &bootstrap.loader_class {
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(flex_linker::frame_label_for_dotted(loader)),
            label_is_anchor: false,
            defines: Vec::new(),
            exports: Vec::new(),
            fonts: Vec::new(),
            abc_name: loader_abc.name,
            abc_data: loader_abc.data,
            extra_abcs: loader_abc.extra,
            abc_lazy: true,
            symbols: Vec::new(),
            control_tags: Vec::new(),
        });
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(app_label),
            label_is_anchor: false,
            defines,
            exports: asset_exports,
            fonts,
            abc_name: merged.name,
            abc_data: merged.data,
            extra_abcs: merged.extra,
            abc_lazy: true,
            symbols: asset_symbols,
            control_tags: Vec::new(),
        });
        flex_linker::format_symbol_class_name(loader)
    } else {
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(app_label),
            label_is_anchor: false,
            defines,
            exports: asset_exports,
            fonts,
            abc_name: merged.name,
            abc_data: merged.data,
            extra_abcs: merged.extra,
            abc_lazy: true,
            symbols: asset_symbols,
            control_tags: Vec::new(),
        });
        flex_linker::format_symbol_class_name(&bootstrap.app_class)
    };
    push_extra_frames(&mut frames, extra_frames, extra_abcs);
    (frames, top_level_class)
}

/// Extra `-frames.frame` shells after the app frame: each frame exports
/// the listed classes not already exported by an earlier frame (mirroring
/// `FlexMovie` frame export). Frames with nothing new carry no `DoABC`
/// (like the reference's empty `fr1` shell); frames with new classes
/// merge just those scripts' ABCs (the reference's per-frame export).
fn push_extra_frames(
    frames: &mut Vec<flex_linker::movie::FlexFrame<'_>>,
    extra_frames: &[FrameEntry],
    extra_abcs: &[Option<FrameAbcs>],
) {
    for (frame, abc) in extra_frames.iter().zip(extra_abcs.iter()) {
        let (name, data, extra) = match abc {
            Some(fa) => (fa.name.clone(), fa.data.clone(), fa.extra.clone()),
            None => (format!("frame{}", frames.len() + 1), Vec::new(), Vec::new()),
        };
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(frame.label.clone()),
            label_is_anchor: false,
            defines: Vec::new(),
            exports: Vec::new(),
            fonts: Vec::new(),
            abc_name: name,
            abc_data: data,
            extra_abcs: extra,
            abc_lazy: true,
            symbols: Vec::new(),
            control_tags: Vec::new(),
        });
    }
}
