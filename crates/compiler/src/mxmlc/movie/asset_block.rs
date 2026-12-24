//! Per-frame asset block: staged `(EmbedAsset, AssetFrame)` pairs run
//! through the shared content-dedup pipeline partitioned by owning
//! frame slot (loader, app, extras — the reference exports each unit's
//! assets on its frame, `SimpleMovie.exportUnitOnFrame` reached per
//! frame from `FlexMovie.java:219-229`; defines land on the earliest
//! frame whose walk reaches the content, `MovieEncoder.define`).

use std::collections::{HashMap, HashSet};

/// One frame's asset outputs: defines/fonts in define order plus the
/// `SymbolClass`/`ExportAssets` bindings that frame exports.
#[derive(Debug, Default)]
pub(crate) struct FrameAssetBlock<'a> {
    pub defines: Vec<swf::Tag<'a>>,
    pub fonts: Vec<swf::Tag<'a>>,
    pub symbols: Vec<ash_linker::movie::FlexSymbol>,
    pub exports: Vec<ash_linker::movie::FlexExport>,
}

/// All frames' asset blocks in slot order (loader slot 0 when a loader
/// frame exists, then the app slot, then extra slots).
#[derive(Debug, Default)]
pub(crate) struct AssetBlock<'a> {
    pub frames: Vec<FrameAssetBlock<'a>>,
    /// Pre-staged XFL `defs()` tags for the app frame (empty on
    /// non-XFL paths).
    pub defs_tags: Vec<swf::Tag<'a>>,
}

impl AssetBlock<'_> {
    /// Every frame's `SymbolClass` bindings in slot order (the shake
    /// roots read the emitted movie's bindings as one list).
    pub(crate) fn all_symbols(&self) -> Vec<ash_linker::movie::FlexSymbol> {
        self.frames
            .iter()
            .flat_map(|frame| frame.symbols.iter().cloned())
            .collect()
    }

    /// Every frame's `ExportAssets` entries in slot order.
    pub(crate) fn all_exports(&self) -> Vec<ash_linker::movie::FlexExport> {
        self.frames
            .iter()
            .flat_map(|frame| frame.exports.iter().cloned())
            .collect()
    }
}

/// Asset block from the linked closure (`SwcLibrary` asset flow at link
/// fidelity — see `stage_movie_assets`): one shared temp-id/dedup walk
/// with global final ids, tag buckets per owning frame (see
/// `ash_linker::finalize_asset_tags_partitioned`). `frame_slots[i]`
/// is asset `i`'s owning slot. Empty for asset-less targets (layouts
/// unchanged) and hermetic runs.
/// Inputs of [`prepare_asset_block`].
#[derive(Clone, Copy)]
pub(crate) struct PrepareAssetBlockInputs<'a> {
    pub prepared: &'a [ash_linker::PreparedAsset],
    pub staged_assets: &'a [ash_linker::EmbedAsset],
    pub frame_slots: &'a [usize],
    pub num_frames: usize,
    pub font_names: &'a [String],
    pub bootstrap: &'a ash_linker::FlexBootstrap,
    pub jobs: usize,
    /// First final character id for staged asset defines (above
    /// any pre-staged frame defines sharing the frame).
    pub first_id: u16,
}

pub(crate) fn prepare_asset_block(
    inputs: PrepareAssetBlockInputs<'_>,
) -> Result<AssetBlock<'_>, ash_linker::LinkError> {
    let PrepareAssetBlockInputs {
        prepared,
        staged_assets,
        frame_slots,
        num_frames,
        font_names,
        bootstrap,
        jobs,
        first_id,
    } = inputs;
    let num_frames = num_frames.max(1);
    let app_slot = usize::from(bootstrap.loader_class.is_some()).min(num_frames - 1);
    let slot_of = |asset_index: usize| frame_slots.get(asset_index).copied().unwrap_or(app_slot);
    let mut temp_tags = Vec::new();
    let mut bindings = Vec::new();
    let mut export_list = Vec::new();
    let mut grids = Vec::new();
    let mut licenses = Vec::new();
    let mut extra_symbols: Vec<(u16, String, usize)> = Vec::new();
    // Temp ids stay local to the dedup walk; `first_id` seeds the
    // FINAL id assignment in finalize (see below), above any
    // pre-staged frame defines sharing the frame.
    let mut next_id: u16 = 1;
    ash_linker::emit_asset_tags_with_jobs(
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
        jobs,
    )?;
    // Owning slot per export, keyed by temp id through the bindings
    // (every export top is a binding top; FXG text wrappers ride
    // `extra_symbols`). `frame.addExport(tag)` exports on the owning
    // unit's frame even when the define itself landed earlier.
    let mut export_owner: HashMap<u16, usize> = HashMap::new();
    for (temp_id, index) in &bindings {
        if let Some(asset_index) = index {
            export_owner
                .entry(*temp_id)
                .or_insert_with(|| slot_of(*asset_index));
        }
    }
    for (temp_id, _name, asset_index) in &extra_symbols {
        export_owner
            .entry(*temp_id)
            .or_insert_with(|| slot_of(*asset_index));
    }
    let export_owners: Vec<Option<usize>> = export_list
        .iter()
        .map(|(temp_id, _)| export_owner.get(temp_id).copied())
        .collect();
    // Additional symbol classes (FXG text wrappers) join the bindings
    // before finalization so the dedup walk rewrites their ids too;
    // names append in the same order below.
    for (id, _name, asset_index) in &extra_symbols {
        bindings.push((*id, Some(*asset_index)));
    }
    // Assets stage on their owning frames: index 1 with a loader frame,
    // else 0 (same `flex2/tools/PostLink.java:123` rule; error context
    // only).
    let asset_frame_tag = ash_linker::frame_abc_name(usize::from(bootstrap.loader_class.is_some()));
    let exempt_tops = ash_linker::fxg_top_ids(&bindings, prepared);
    let (per_frame, define_export_frames) = ash_linker::finalize_asset_tags_partitioned(
        &temp_tags,
        &mut bindings,
        &mut export_list,
        grids,
        licenses,
        &exempt_tops,
        frame_slots,
        num_frames,
        &asset_frame_tag,
        first_id.max(1),
    )?;
    let frames_exports =
        partition_exports(export_list, export_owners, define_export_frames, num_frames);
    // `bindings` is pushed once per asset in asset order, so slot ==
    // asset index lines up (same invariant as `link_flex_movie`);
    // additional symbol classes (FXG text wrappers) append after the
    // main entries in both parallel tables.
    let mut binding_frames: Vec<usize> = (0..staged_assets.len()).map(&slot_of).collect();
    for (_id, _name, asset_index) in &extra_symbols {
        binding_frames.push(slot_of(*asset_index));
    }
    let mut dotted: Vec<String> = staged_assets
        .iter()
        .map(|asset| ash_linker::format_symbol_class_name(&asset.class_name))
        .collect();
    for (_id, name, _asset_index) in extra_symbols {
        dotted.push(ash_linker::format_symbol_class_name(&name));
    }
    let frames_symbols =
        partition_symbols(&dotted, &bindings, &binding_frames, app_slot, num_frames);
    let frames = per_frame
        .into_iter()
        .zip(frames_symbols)
        .zip(frames_exports)
        .map(|(((defines, fonts), symbols), exports)| FrameAssetBlock {
            defines,
            fonts,
            symbols,
            exports,
        })
        .collect();
    Ok(AssetBlock {
        frames,
        defs_tags: Vec::new(),
    })
}

/// Exports are name-keyed (`Frame.exportDefs`): staged-twice symbols
/// export once, on their first exporter's frame (falling back to the
/// define's frame when no binding claimed the export).
fn partition_exports(
    export_list: Vec<(u16, String)>,
    export_owners: Vec<Option<usize>>,
    define_export_frames: Vec<usize>,
    num_frames: usize,
) -> Vec<Vec<ash_linker::movie::FlexExport>> {
    let mut frames_exports: Vec<Vec<ash_linker::movie::FlexExport>> =
        (0..num_frames).map(|_| Vec::new()).collect();
    let mut seen_exports: HashSet<String> = HashSet::new();
    for ((id, name), (owner, define_frame)) in export_list
        .into_iter()
        .zip(export_owners.into_iter().zip(define_export_frames))
    {
        if !seen_exports.insert(name.clone()) {
            continue;
        }
        let slot = owner.unwrap_or(define_frame).min(num_frames - 1);
        frames_exports[slot].push(ash_linker::movie::FlexExport { id, name });
    }
    frames_exports
}

/// `SymbolClass` bindings partitioned by owning frame, in
/// `symbol_class_order` within each frame. Staged-twice symbols bind
/// once (`(id, class)` key).
fn partition_symbols(
    dotted: &[String],
    bindings: &[(u16, Option<usize>)],
    binding_frames: &[usize],
    app_slot: usize,
    num_frames: usize,
) -> Vec<Vec<ash_linker::movie::FlexSymbol>> {
    let mut frames_symbols: Vec<Vec<ash_linker::movie::FlexSymbol>> =
        (0..num_frames).map(|_| Vec::new()).collect();
    let mut seen_symbols: HashSet<(u16, String)> = HashSet::new();
    for &slot in &ash_linker::symbol_class_order(dotted) {
        let frame = binding_frames
            .get(slot)
            .copied()
            .unwrap_or(app_slot)
            .min(num_frames - 1);
        let symbol = ash_linker::movie::FlexSymbol {
            id: bindings[slot].0,
            class_name: dotted[slot].clone(),
        };
        if seen_symbols.insert((symbol.id, symbol.class_name.clone())) {
            frames_symbols[frame].push(symbol);
        }
    }
    frames_symbols
}
