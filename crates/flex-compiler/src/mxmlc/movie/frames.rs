//! FlexMovie frame assembly (extracted from [`super::link::link_movie`]
//! along phase seams): input checks, ABC merge, asset block, frame shells.
//! Helpers only borrow the caller's staged assets, so emitted tags never
//! outlive their source buffers.

use std::collections::HashSet;

use crate::mxmlc::staging::FrameEntry;

use super::asset_block::{AssetBlock, FrameAssetBlock};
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

#[expect(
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
    jobs: usize,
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
        jobs,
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
            jobs,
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
        frame_abcs(app_refs, debug, optimize, jobs, &app_name, &keep_metadata),
        extra_out,
    )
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
        frames: mut blocks,
        defs_tags,
    } = assets;
    let has_loader = bootstrap.loader_class.is_some();
    let app_slot = usize::from(has_loader);
    // XFL `defs()` tags join the app frame (Java `MovieEncoder`
    // references phase for character definitions; the linker
    // emit defers any control tags staged here to the control
    // position after SymbolClass). Non-XFL paths pass an empty
    // vector, so frame bytes are unchanged.
    while blocks.len() <= app_slot + extra_frames.len() {
        blocks.push(FrameAssetBlock::default());
    }
    blocks[app_slot].defines.extend(defs_tags);
    let take_block = |blocks: &mut Vec<FrameAssetBlock<'a>>, slot: usize| {
        if slot < blocks.len() {
            std::mem::take(&mut blocks[slot])
        } else {
            FrameAssetBlock::default()
        }
    };
    let mut frames = Vec::new();
    let top_level_class = if let Some(loader) = &bootstrap.loader_class {
        let loader_block = take_block(&mut blocks, 0);
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(flex_linker::frame_label_for_dotted(loader)),
            label_is_anchor: false,
            defines: loader_block.defines,
            exports: loader_block.exports,
            fonts: loader_block.fonts,
            abc_name: loader_abc.name,
            abc_data: loader_abc.data,
            extra_abcs: loader_abc.extra,
            abc_lazy: true,
            symbols: loader_block.symbols,
            control_tags: Vec::new(),
        });
        let app_block = take_block(&mut blocks, app_slot);
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(app_label),
            label_is_anchor: false,
            defines: app_block.defines,
            exports: app_block.exports,
            fonts: app_block.fonts,
            abc_name: merged.name,
            abc_data: merged.data,
            extra_abcs: merged.extra,
            abc_lazy: true,
            symbols: app_block.symbols,
            control_tags: Vec::new(),
        });
        flex_linker::format_symbol_class_name(loader)
    } else {
        let app_block = take_block(&mut blocks, app_slot);
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(app_label),
            label_is_anchor: false,
            defines: app_block.defines,
            exports: app_block.exports,
            fonts: app_block.fonts,
            abc_name: merged.name,
            abc_data: merged.data,
            extra_abcs: merged.extra,
            abc_lazy: true,
            symbols: app_block.symbols,
            control_tags: Vec::new(),
        });
        flex_linker::format_symbol_class_name(&bootstrap.app_class)
    };
    push_extra_frames(
        &mut frames,
        extra_frames,
        extra_abcs,
        &mut blocks,
        app_slot + 1,
    );
    (frames, top_level_class)
}

/// Extra `-frames.frame` shells after the app frame: each frame exports
/// the listed classes not already exported by an earlier frame (mirroring
/// `FlexMovie` frame export). Frames with nothing new carry no `DoABC`
/// (like the reference's empty `fr1` shell); frames with new classes
/// merge just those scripts' ABCs (the reference's per-frame export).
fn push_extra_frames<'a>(
    frames: &mut Vec<flex_linker::movie::FlexFrame<'a>>,
    extra_frames: &[FrameEntry],
    extra_abcs: &[Option<FrameAbcs>],
    blocks: &mut [FrameAssetBlock<'a>],
    first_extra_slot: usize,
) {
    for (index, (frame, abc)) in extra_frames.iter().zip(extra_abcs.iter()).enumerate() {
        let (name, data, extra) = match abc {
            Some(fa) => (fa.name.clone(), fa.data.clone(), fa.extra.clone()),
            None => (format!("frame{}", frames.len() + 1), Vec::new(), Vec::new()),
        };
        let block = blocks
            .get_mut(first_extra_slot + index)
            .map_or_else(FrameAssetBlock::default, std::mem::take);
        frames.push(flex_linker::movie::FlexFrame {
            label: Some(frame.label.clone()),
            label_is_anchor: false,
            defines: block.defines,
            exports: block.exports,
            fonts: block.fonts,
            abc_name: name,
            abc_data: data,
            extra_abcs: extra,
            abc_lazy: true,
            symbols: block.symbols,
            control_tags: Vec::new(),
        });
    }
}
