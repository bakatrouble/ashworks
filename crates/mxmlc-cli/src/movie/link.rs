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
    let MovieLinkInputs {
        units,
        framework,
        externs,
        bootstrap,
        extra_frames,
        config,
        debug,
        optimize,
        reachable,
        rsl_links,
        keep_metadata,
        registration_records,
        defs_tags,
    } = inputs;
    let registration = flex_linker::RegistrationOutputs::from_records(registration_records);

    super::frames::check_link_inputs(units, framework, externs, bootstrap, extra_frames)?;
    // App-frame merge plus per-extra-frame exports (frame classes move
    // off the app frame onto their frames).
    let rsl_stub = (!rsl_links.is_empty()).then(|| flex_linker::rsl_abc_bytes(rsl_links));
    let (loader_merged, merged, extra_abcs) = super::frames::merge_frame_abcs(
        units,
        framework,
        extra_frames,
        reachable,
        debug,
        optimize,
        bootstrap.loader_class.as_deref(),
        rsl_stub.as_deref(),
        &keep_metadata,
    );

    let app_label = bootstrap
        .app_label
        .clone()
        .unwrap_or_else(|| flex_linker::frame_label_for_dotted(&bootstrap.app_class));
    // The loader frame carries the claimed SystemManager closure (plus
    // the generated loader unit, RSL list included in its code); the
    // bare RSL stub remains only for loader-less fallback shapes.
    let loader_abc = loader_merged
        .unwrap_or_else(|| super::frame_abcs::FrameAbcs::stub(&flex_linker::frame_abc_name(0)));

    // Asset block from the linked closure (`SwcLibrary` asset flow at link
    // fidelity — see `stage_movie_assets`): the staged assets and the
    // prepared pipeline stay owned here so the emitted tags cannot
    // outlive their source buffers.
    let staged_assets = stage_movie_assets(units, reachable, framework, bootstrap);
    let (prepared, font_names) = flex_linker::prepare_assets(&staged_assets)?;
    let assets =
        super::frames::prepare_asset_block(&prepared, &staged_assets, &font_names, bootstrap)?;
    let assets = super::frames::AssetBlock {
        defs_tags,
        ..assets
    };
    let (mut frames, top_level_class) = super::frames::build_frames(
        bootstrap,
        app_label,
        loader_abc,
        merged,
        assets,
        extra_frames,
        &extra_abcs,
    );
    // §3: timeline symbols join the app frame's symbol bindings and
    // unmerged DoABC tail; the document class replaces topLevelClass
    // (its id-0 root link is appended by the emit walk).
    if !registration.symbols.is_empty() || registration.root_class.is_some() {
        let app_index = frames.len() - 1 - extra_frames.len();
        let app = &mut frames[app_index];
        app.symbols.extend(registration.symbols);
        app.extra_abcs.extend(registration.extra_abcs);
    }
    let top_level_class = registration.root_class.unwrap_or(top_level_class);

    let spec = flex_linker::FlexMovieSpec {
        config,
        top_level_class: Some(top_level_class),
        frames,
    };
    let bytes = flex_linker::movie::emit_movie(spec)?;
    Ok(bytes)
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
