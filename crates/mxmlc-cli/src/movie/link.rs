use std::collections::HashSet;

use super::MovieSettings;
use super::assets::stage_movie_assets;
use crate::staging::FrameEntry;

/// Shared link inputs for [`link_movie`] (mirrors the `LinkerAPI.link`
/// slice the CLI owns: units, framework closure, externs, bootstrap).
pub struct MovieLinkInputs<'a> {
    pub units: &'a [flex_linker::LinkUnit],
    pub framework: &'a [flex_linker::FrameworkScript],
    pub externs: &'a HashSet<String>,
    pub bootstrap: &'a flex_linker::FlexBootstrap,
    pub extra_frames: &'a [FrameEntry],
    pub config: flex_linker::FlexMovieConfig,
    pub debug: bool,
    /// `-compiler.optimize`: gates the PostLink Encoder peephole in
    /// the frame merge (off ⇒ `callproperty; pop` stays as emitted).
    pub optimize: bool,
    /// Stage 4 explicit ABC-optimizer opt-in: when `Some`, each
    /// merged frame ABC is run through it before SWF embed (see
    /// `docs/workflow/optimizer-stage4.md`). `None` (the default
    /// everywhere, including a resolved `compiler.optimize=true`)
    /// keeps merge output byte-identical.
    pub optimizer: Option<abc::OptimizeConfig>,
    /// Units reachable from the link roots (reference
    /// `DependencyWalker.traverse`): only these export ABCs onto frames.
    pub reachable: &'a std::collections::HashSet<String>,
    /// Dynamic RSL link entries: the loader frame's ABC carries them in its
    /// constant pool (mirrors the reference loader's `cdRsls` array).
    /// Empty when statically linked.
    pub rsl_links: &'a [flex_linker::RslLink],
    /// User `-compiler.keep-as3-metadata` names (PostLink keep-set
    /// base; linked libraries' catalog lists union onto it).
    pub keep_metadata: Vec<String>,
    /// `-jobs` worker cap for parallel merge remapping
    /// (slice 15) and the optimizer per-body pipeline
    /// (slice 17); `1` keeps both serial.
    pub jobs: usize,
    /// XFL §3 timeline registration records (from lowering).
    /// Empty for every non-XFL compile — the emitter behavior is
    /// unchanged then. The payload adapter supplies the records.
    pub registration_records: &'a [flex_linker::RegistrationRecord],
    /// Pre-staged XFL `defs()` tags (character definitions, e.g.
    /// `DefineSprite`) for the app frame. Empty on non-XFL paths;
    /// ids must already carry the same remap as `registration_records`.
    /// Moved (never cloned) into the app frame's `defines`.
    pub defs_tags: Vec<swf::Tag<'a>>,
}

/// Assemble + emit the FlexMovie (`emit_movie` order): loader frame(s),
/// app frame with the merged ABCs, extra `-frames.frame` shells.
///
/// ABC inputs mirror the `SimpleMovie`/`FlexMovie` frame export order
/// (framework scripts in closure order, then units in driver order —
/// `inherits` is empty at this stage so no topo-sort applies) merged with
/// the `PostLink` options; a merge failure falls back to a stub (mirrors
/// `PostLink` skipping a frame that fails to merge — linking never fails
/// because of this pass).
/// Assemble + emit the FlexMovie (`emit_movie` order): loader frame(s),
/// app frame with the merged ABCs, extra `-frames.frame` shells.
///
/// ABC inputs mirror the `SimpleMovie`/`FlexMovie` frame export order
/// (framework scripts in closure order, then units in driver order —
/// `inherits` is empty at this stage so no topo-sort applies) merged with
/// the `PostLink` options; a merge failure falls back to a stub (mirrors
/// `PostLink` skipping a frame that fails to merge — linking never fails
/// because of this pass).
pub fn link_movie(inputs: MovieLinkInputs<'_>) -> Result<Vec<u8>, flex_linker::LinkError> {
    link_movie_reported(inputs).map(|(bytes, _reports)| bytes)
}

/// [`link_movie`] plus the stage 4 optimizer reports (one per frame
/// ABC processed, in loader/app/extra order) when an explicit
/// optimizer was requested.
pub fn link_movie_reported(
    inputs: MovieLinkInputs<'_>,
) -> Result<(Vec<u8>, Vec<abc::OptimizeReport>), flex_linker::LinkError> {
    let MovieLinkInputs {
        units,
        framework,
        externs,
        bootstrap,
        extra_frames,
        config,
        debug,
        optimize,
        optimizer,
        jobs,
        reachable,
        rsl_links,
        keep_metadata,
        registration_records,
        defs_tags,
    } = inputs;
    let mut registration = flex_linker::RegistrationOutputs::from_records(registration_records);

    super::frames::check_link_inputs(units, framework, externs, bootstrap, extra_frames)?;
    // App-frame merge plus per-extra-frame exports (frame classes move
    // off the app frame onto their frames).
    let rsl_stub = (!rsl_links.is_empty()).then(|| flex_linker::rsl_abc_bytes(rsl_links));
    let (mut loader_merged, mut merged, mut extra_abcs) = super::frames::merge_frame_abcs(
        units,
        framework,
        extra_frames,
        reachable,
        debug,
        optimize,
        jobs,
        bootstrap.loader_class.as_deref(),
        rsl_stub.as_deref(),
        &keep_metadata,
    );
    // Asset block from the linked closure (`SwcLibrary` asset flow at link
    // fidelity — see `stage_movie_assets`): the staged assets and the
    // prepared pipeline stay owned here so the emitted tags cannot
    // outlive their source buffers. Staged before the optimizer
    // (stage 5b): the block's `SymbolClass`/`ExportAssets` lists
    // are exactly the SWF bindings `build_frames` emits, so the
    // tree-shaking roots extracted below describe the emitted
    // movie, not a reconstruction of it. Asset staging reads only
    // units/framework/bootstrap, never the merged ABC bytes, so
    // moving it ahead of the optimize point changes no output.
    let staged = stage_movie_assets(units, reachable, framework, bootstrap, extra_frames);
    let (staged_assets, staged_frames): (
        Vec<flex_linker::EmbedAsset>,
        Vec<super::assets::AssetFrame>,
    ) = staged.into_iter().unzip();
    let has_loader = bootstrap.loader_class.is_some();
    let num_frames = usize::from(has_loader) + 1 + extra_frames.len();
    let frame_slots: Vec<usize> = staged_frames
        .iter()
        .map(|frame| frame.slot(has_loader))
        .collect();
    let (prepared, font_names) = flex_linker::prepare_assets(&staged_assets)?;
    let assets = super::asset_block::prepare_asset_block(
        &prepared,
        &staged_assets,
        &frame_slots,
        num_frames,
        &font_names,
        bootstrap,
    )?;
    let assets = super::asset_block::AssetBlock {
        defs_tags,
        ..assets
    };

    // Stage 4: explicit opt-in only. Each frame ABC (merged, or
    // per-script in debug/unmerged mode) runs through the ABC
    // optimizer before SWF embed; unsupported input falls back to
    // the unoptimized bytes with an `Unavailable` report (never
    // partial/invalid bytes). No config => byte-identical output.
    // Stage 5b: extract the SWF reachability roots and pass them
    // only when the whole movie is provably a closed world
    // (single merged ABC unit, no loader/RSL/registration/
    // extra-frame shapes); otherwise every unit records the
    // bounded `NotClosed` reason and tree shaking does not run.
    let shake_roots = movie_shake_roots(
        bootstrap,
        &assets,
        extra_frames,
        &registration,
        !rsl_links.is_empty(),
        bootstrap.loader_class.is_some() || loader_merged.is_some(),
        loader_merged.is_some()
            || !merged.extra.is_empty()
            || extra_abcs.iter().any(Option::is_some),
    );
    let mut optimize_reports: Vec<abc::OptimizeReport> = Vec::new();
    if let Some(config) = optimizer {
        optimize_frames(
            &mut loader_merged,
            &mut merged,
            &mut extra_abcs,
            config,
            jobs,
            &shake_roots,
            &mut optimize_reports,
        );
    }

    let app_label = app_frame_label(bootstrap);
    // The loader frame carries the claimed SystemManager closure (plus
    // the generated loader unit, RSL list included in its code); the
    // bare RSL stub remains only for loader-less fallback shapes.
    let loader_abc = loader_frame_abc(loader_merged);

    let (mut frames, top_level_class) = super::frames::build_frames(
        bootstrap,
        app_label,
        loader_abc,
        merged,
        assets,
        extra_frames,
        &extra_abcs,
    );
    apply_registration(&mut frames, &mut registration, extra_frames.len());
    let top_level_class = registration.root_class.unwrap_or(top_level_class);

    let spec = flex_linker::FlexMovieSpec {
        config,
        top_level_class: Some(top_level_class),
        frames,
    };
    let bytes = flex_linker::movie::emit_movie(spec)?;
    Ok((bytes, optimize_reports))
}

/// §3: timeline symbols join the app frame's symbol bindings and
/// unmerged DoABC tail (the document-class override stays at the
/// call site; its id-0 root link is appended by the emit walk).
fn apply_registration(
    frames: &mut [flex_linker::movie::FlexFrame<'_>],
    registration: &mut flex_linker::RegistrationOutputs,
    extra_frames_len: usize,
) {
    if !registration.symbols.is_empty() || registration.root_class.is_some() {
        let app_index = frames.len() - 1 - extra_frames_len;
        let app = &mut frames[app_index];
        app.symbols
            .extend(std::mem::take(&mut registration.symbols));
        app.extra_abcs
            .extend(std::mem::take(&mut registration.extra_abcs));
    }
}

/// Loader-frame ABC or the bare stub for loader-less fallback shapes.
fn loader_frame_abc(
    loader_merged: Option<super::frame_abcs::FrameAbcs>,
) -> super::frame_abcs::FrameAbcs {
    loader_merged
        .unwrap_or_else(|| super::frame_abcs::FrameAbcs::stub(&flex_linker::frame_abc_name(0)))
}

/// App-frame label: the bootstrap label, else the dotted app class.
fn app_frame_label(bootstrap: &flex_linker::FlexBootstrap) -> String {
    bootstrap
        .app_label
        .clone()
        .unwrap_or_else(|| flex_linker::frame_label_for_dotted(&bootstrap.app_class))
}

/// Stage 5b root supply for this movie: extract the SWF
/// reachability roots from the staged asset block/bookkeeping
/// and apply the closed-world gate (see `super::optroots`).
#[allow(
    clippy::too_many_arguments,
    reason = "the gate's inputs are exactly the movie facts link_movie_reported already computed"
)]
fn movie_shake_roots(
    bootstrap: &flex_linker::FlexBootstrap,
    assets: &super::asset_block::AssetBlock<'_>,
    extra_frames: &[FrameEntry],
    registration: &flex_linker::RegistrationOutputs,
    rsl_present: bool,
    loader_present: bool,
    multiple_units: bool,
) -> abc::TreeShakeRoots {
    let asset_symbols = assets.all_symbols();
    let asset_exports = assets.all_exports();
    let swf_roots = super::optroots::SwfReachabilityRoots::from_movie(
        bootstrap,
        &asset_symbols,
        &asset_exports,
        extra_frames,
        registration,
    );
    super::optroots::closed_world_roots(
        &swf_roots,
        &super::optroots::ClosedWorldShape {
            rsl_present,
            loader_present,
            registration_present: !registration.symbols.is_empty()
                || !registration.extra_abcs.is_empty()
                || registration.root_class.is_some(),
            extra_frames_present: !extra_frames.is_empty(),
            multiple_units,
        },
    )
}

/// Run the stage 4/5b optimizer over every frame ABC in
/// loader/app/extra order, collecting one report per ABC.
/// Slice 17: `-jobs` (already on `MovieLinkInputs`) caps the
/// ABC optimizer's parallel per-body pipeline; frame order and
/// reports are unchanged at every jobs value.
fn optimize_frames(
    loader: &mut Option<super::frame_abcs::FrameAbcs>,
    merged: &mut super::frame_abcs::FrameAbcs,
    extras: &mut [Option<super::frame_abcs::FrameAbcs>],
    config: abc::OptimizeConfig,
    jobs: usize,
    shake_roots: &abc::TreeShakeRoots,
    reports: &mut Vec<abc::OptimizeReport>,
) {
    let mut config = config;
    config.jobs = jobs;
    if let Some(loader) = loader {
        super::frame_abcs::optimize_frame_abcs(loader, config, shake_roots, reports);
    }
    super::frame_abcs::optimize_frame_abcs(merged, config, shake_roots, reports);
    for extra in extras.iter_mut().flatten() {
        super::frame_abcs::optimize_frame_abcs(extra, config, shake_roots, reports);
    }
}

/// Build the [`flex_linker::FlexMovieConfig`] from resolved [`MovieSettings`]
/// (volatile stamps left `None` = now, mirroring the reference stamping
/// `System.currentTimeMillis()` / today into `ProductInfo` / `Metadata`).
#[must_use]
pub fn movie_config(
    settings: &MovieSettings,
    metadata_payload: Option<String>,
    swf_version: u8,
    debug: bool,
    advanced_telemetry: bool,
    compress: bool,
) -> flex_linker::FlexMovieConfig {
    // The SWF field is a 16.16 Fixed; clamp to 2^24 so the u32 -> f32 cast is
    // exact (`parse_positive` only rejects non-positive input, so a huge CLI
    // value would otherwise lose precision; anything above 2^24 fps is
    // garbage-in anyway).
    #[allow(
        clippy::cast_precision_loss,
        reason = "clamped to 2^24, exactly representable in f32, so the u32 cast cannot lose precision"
    )]
    let frame_rate = settings.frame_rate.min(1 << 24) as f32;
    flex_linker::FlexMovieConfig {
        swf_version,
        width_px: settings.width,
        height_px: settings.height,
        frame_rate,
        background: settings.background,
        use_network: settings.use_network,
        debug,
        advanced_telemetry,
        // `Configuration.getMetadata()` is null when neither the config
        // `<metadata>` block nor any `-metadata.*` flag is set (e.g. a
        // self-sufficient overlay config): no `Metadata` tag then.
        metadata: metadata_payload.is_some(),
        metadata_date: None,
        metadata_xml: metadata_payload,
        script_limits: Some(settings.script_limits),
        product_build: flex_linker::FLEX_BUILD_NUMBER,
        product_date: None,
        compress,
    }
}
/// `-projector=<file>`: the reference prepends the projector stub file
/// byte-for-byte to the SWF (`ProjectorWriter`); an unresolvable path
/// falls back to the plain SWF silently.
pub(crate) fn prepend_projector(bytes: Vec<u8>, projector: Option<&str>) -> Vec<u8> {
    let Some(path) = projector else {
        return bytes;
    };
    match std::fs::read(path) {
        Ok(stub) => {
            let mut out = stub;
            out.extend_from_slice(&bytes);
            out
        }
        Err(_) => bytes,
    }
}
