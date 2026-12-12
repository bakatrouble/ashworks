//! FlexMovie frame assembly (extracted from [`super::link::link_movie`]
//! along phase seams): input checks, ABC merge, asset block, frame shells.
//! Helpers only borrow the caller's staged assets, so emitted tags never
//! outlive their source buffers.

use std::collections::HashSet;

use crate::staging::FrameEntry;

use super::frame_abcs::{FrameAbcs, frame_abcs, merge_extra_frames, unit_abc_name};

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
/// Script indices claimed by each extra frame, seeded with prior claims.
fn claim_frame_scripts(
    framework: &[flex_linker::FrameworkScript],
    extra_frames: &[FrameEntry],
    mut claimed_set: HashSet<usize>,
) -> (Vec<Vec<usize>>, HashSet<usize>) {
    let mut claimed: Vec<Vec<usize>> = vec![Vec::new(); extra_frames.len()];
    for (index, frame) in extra_frames.iter().enumerate() {
        for class in &frame.classes {
            let dotted = class.replace(':', ".");
            for (script_index, script) in framework.iter().enumerate() {
                if claimed_set.contains(&script_index) {
                    continue;
                }
                if script.defs.iter().any(|def| def == class || def == &dotted) {
                    claimed[index].push(script_index);
                    claimed_set.insert(script_index);
                    break;
                }
            }
        }
    }
    (claimed, claimed_set)
}

/// App-frame ABC refs in export order: reachable root units first, then
/// the rest, then unclaimed framework scripts (reference
/// `DependencyWalker.traverse` visit order).
fn collect_app_refs<'a>(
    units: &'a [flex_linker::LinkUnit],
    framework: &'a [flex_linker::FrameworkScript],
    reachable: &HashSet<String>,
    claimed_set: &HashSet<usize>,
    unit_stub: &'a [u8],
    skip_unit_names: &HashSet<String>,
) -> Vec<(String, &'a [u8])> {
    let mut app_refs: Vec<(String, &[u8])> = Vec::new();
    let mut roots_first: Vec<&flex_linker::LinkUnit> = Vec::new();
    let mut rest: Vec<&flex_linker::LinkUnit> = Vec::new();
    for unit in units {
        if unit.is_root {
            roots_first.push(unit);
        } else {
            rest.push(unit);
        }
    }
    for unit in roots_first.into_iter().chain(rest) {
        if unit.name.starts_with("internal:") {
            continue;
        }
        // Loader-frame units (generated loader, bundles) export on
        // frame 1, not the app frame.
        if skip_unit_names.contains(&unit.name) {
            continue;
        }
        if flex_linker::is_version_stamp(&unit.name, &unit.definitions) {
            continue;
        }
        // Unreachable units (theme style modules, unused bundles) never
        // export — reference `DependencyWalker.traverse` only visits the
        // frame classes' closure.
        if !reachable.contains(&unit.name) {
            continue;
        }
        let bytes = if unit.abc.is_empty() {
            unit_stub
        } else {
            unit.abc.as_slice()
        };
        app_refs.push((unit_abc_name(unit), bytes));
    }
    for (index, script) in framework.iter().enumerate() {
        if !claimed_set.contains(&index) {
            app_refs.push((script.script_name.clone(), script.abc.as_slice()));
        }
    }
    app_refs
}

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
    // order): main unit first, then reachable units in driver order,
    // then unclaimed framework scripts in closure order.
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
    let app_refs = collect_app_refs(
        units,
        framework,
        reachable,
        &claimed_set,
        &unit_stub,
        &skip_names,
    );
    let frame_base = if loader_class.is_some() { 3 } else { 2 };
    let extra_out = merge_extra_frames(framework, &claimed, debug, frame_base, &keep_metadata);
    let loader_out = loader_class.map(|_| {
        let mut refs: Vec<(String, &[u8])> = Vec::new();
        for &index in &loader_units {
            let bytes = if units[index].abc.is_empty() {
                unit_stub.as_slice()
            } else {
                units[index].abc.as_slice()
            };
            refs.push((unit_abc_name(&units[index]), bytes));
        }
        refs.extend(loader_scripts.iter().map(|&index| {
            (
                framework[index].script_name.clone(),
                framework[index].abc.as_slice(),
            )
        }));
        let mut out = frame_abcs(refs, debug, "frame1", &keep_metadata);
        if let Some(rsl) = rsl_abc {
            out.data = flex_linker::append_pool_strings(&out.data, rsl);
        }
        out
    });
    let app_name = if loader_class.is_some() {
        "frame2"
    } else {
        "frame1"
    };
    (
        loader_out,
        frame_abcs(app_refs, debug, app_name, &keep_metadata),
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
        &mut next_id,
    )?;
    let (defines, fonts) = flex_linker::finalize_asset_tags(
        &temp_tags,
        &mut bindings,
        &mut export_list,
        grids,
        licenses,
        if bootstrap.loader_class.is_some() {
            "frame2"
        } else {
            "frame1"
        },
    )?;
    // Exports are name-keyed (`Frame.exportDefs`): staged-twice symbols export once.
    let mut seen_exports: HashSet<String> = HashSet::new();
    export_list.retain(|(_, name)| seen_exports.insert(name.clone()));
    // `bindings` is pushed once per asset in asset order, so slot ==
    // asset index lines up (same invariant as `link_flex_movie`).
    let dotted: Vec<String> = staged_assets
        .iter()
        .map(|asset| flex_linker::format_symbol_class_name(&asset.class_name))
        .collect();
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
        defines,
        fonts,
        asset_symbols,
        asset_exports,
    } = assets;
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
