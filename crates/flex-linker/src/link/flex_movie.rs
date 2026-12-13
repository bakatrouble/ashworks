//! `link::flex_movie`: split from `link.rs`.
use super::finalize::symbol_class_order;
use super::inner::build_asset_tags;
use super::prepare::prepare_assets;
use super::topo::{topo_order, unresolved_symbols};
use super::types::{
    EmbedAsset, LinkConfig, LinkError, LinkUnit, PostLink, format_symbol_class_name,
    minimal_abc_bytes,
};
use crate::movie::{
    FlexExport, FlexFrame, FlexMovieConfig, FlexMovieSpec, FlexSymbol, emit_movie,
    frame_label_for_dotted,
};
use std::collections::HashSet;

/// FlexMovie bootstrap wiring: which class is the application, and (for
/// preloaded `mx.core.Application` / themed builds) which generated loader
/// class owns frame 1.
///
/// Mirrors `FlexMovie.prelink`: the `loaderClass` chain walks first, so
/// frame 1 carries the loader (`_App_mx_managers_SystemManager`,
/// `_App_mx_core_FlexModuleFactory`) and frame 2 the app. `None` loader →
/// single-frame `SimpleMovie` shape (pure AS3, components).
#[derive(Debug, Clone)]
pub struct FlexBootstrap {
    /// Main application class (dotted or colon form).
    pub app_class: String,
    /// Generated loader class for frame 1 (`None` → single frame).
    pub loader_class: Option<String>,
    /// Frame-2 label override; defaults to the sanitized app class.
    pub app_label: Option<String>,
}

impl FlexBootstrap {
    /// Single-frame app (no preloader): one `DoABC2`, root `SymbolClass`.
    #[must_use]
    pub fn single_frame(app_class: &str) -> Self {
        Self {
            app_class: app_class.to_string(),
            loader_class: None,
            app_label: None,
        }
    }

    /// Preloaded app: frame 1 = `loader_class`, frame 2 = `app_class`.
    #[must_use]
    pub fn preloaded(app_class: &str, loader_class: &str) -> Self {
        Self {
            app_class: app_class.to_string(),
            loader_class: Some(loader_class.to_string()),
            app_label: None,
        }
    }
}

/// FlexMovie-faithful link: frame/loader/bootstrap arrangement + asset
/// `Define*` tags via `flex-media`, laid out by [`crate::movie`].
///
/// Frame plan (mirrors `FlexMovie.prelink` + `MovieEncoder` order):
/// single frame (`loader_class == None`) → `FrameLabel(app)`, asset
/// `Define*`s, `ExportAssets?`, fonts, one `DoABC2(frame_abc_name(0),
/// LAZY_INITIALIZE)`, `SymbolClass(assets + 0 => app)`; preloaded →
/// frame 1 `FrameLabel(loader)` + `DoABC2(frame_abc_name(0))` +
/// `SymbolClass(0 => loader)`, frame 2 `FrameLabel(app)` + assets +
/// `DoABC2(frame_abc_name(1))` + `SymbolClass(assets)`. The name is the
/// frame index, not the label: Java names the merged ABC `"frame" +
/// (i + 1)` in `PostLink.run(Movie)`.
///
/// ABC payloads are per-frame stubs ([`minimal_abc_bytes`]): the real
/// PostLink merge is blocker-1 work. Loader/app classes resolve like
/// `FlexMovie` frame classes — must be defined, SWC-provided, or extern.
/// Frames for the bootstrap: loader frame + app frame (preloaded) or a
/// single app frame, with PostLink-merge placeholder ABCs (blocker 1 owns
/// the real ABC merge).
///
/// `frameN` is derived from the frame's index, never from its label:
/// `flex2/tools/PostLink.java:123`, `merge(f.doABCs, ..., "frame" + (i + 1))`
/// in `PostLink.run(Movie)`. The Rust postlink pass uses the same rule
/// (`crate::postlink::merge_frame`).
fn frame_abc_name(index: usize) -> String {
    format!("frame{}", index + 1)
}

fn movie_frames<'a>(
    bootstrap: &FlexBootstrap,
    defines: Vec<swf::Tag<'a>>,
    exports: Vec<FlexExport>,
    fonts: Vec<swf::Tag<'a>>,
    symbols: Vec<FlexSymbol>,
) -> (Vec<FlexFrame<'a>>, String) {
    let frame2_label = bootstrap
        .app_label
        .clone()
        .unwrap_or_else(|| frame_label_for_dotted(&bootstrap.app_class));
    // PostLink-merge placeholder (blocker 1 owns the real ABC merge).
    let stub = || minimal_abc_bytes();
    // `abc_name` is filled by position below, as Java names it while
    // walking `movie.frames` rather than off the frame's label.
    let (mut frames, top) = match &bootstrap.loader_class {
        Some(loader) => (
            vec![
                FlexFrame {
                    label: Some(frame_label_for_dotted(loader)),
                    label_is_anchor: false,
                    defines: Vec::new(),
                    exports: Vec::new(),
                    fonts: Vec::new(),
                    abc_name: String::new(),
                    abc_data: stub(),
                    extra_abcs: Vec::new(),
                    abc_lazy: true,
                    symbols: Vec::new(),
                    control_tags: Vec::new(),
                },
                FlexFrame {
                    label: Some(frame2_label),
                    label_is_anchor: false,
                    defines,
                    exports,
                    fonts,
                    abc_name: String::new(),
                    abc_data: stub(),
                    extra_abcs: Vec::new(),
                    abc_lazy: true,
                    symbols,
                    control_tags: Vec::new(),
                },
            ],
            format_symbol_class_name(loader),
        ),
        None => (
            vec![FlexFrame {
                label: Some(frame2_label),
                label_is_anchor: false,
                defines,
                exports,
                fonts,
                abc_name: String::new(),
                abc_data: stub(),
                extra_abcs: Vec::new(),
                abc_lazy: true,
                symbols,
                control_tags: Vec::new(),
            }],
            format_symbol_class_name(&bootstrap.app_class),
        ),
    };
    for (index, frame) in frames.iter_mut().enumerate() {
        frame.abc_name = frame_abc_name(index);
    }
    (frames, top)
}

pub fn link_flex_movie<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    config: &LinkConfig,
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
    post_link: Option<&dyn PostLink>,
    assets: &[EmbedAsset],
    bootstrap: &FlexBootstrap,
) -> Result<Vec<u8>, LinkError> {
    // Loader/app classes are framework-provided in the real pipeline
    // (generated units or SWC scripts), so seed them as externs; a class
    // referenced but defined nowhere still fails below.
    let mut effective: HashSet<String> = externs.iter().cloned().collect();
    for class in std::iter::once(&bootstrap.app_class).chain(bootstrap.loader_class.iter()) {
        effective.insert(class.clone());
        effective.insert(class.replace(':', "."));
        effective.insert(class.replace('.', ":"));
    }
    let missing = unresolved_symbols(units, swc, &effective);
    if let Some(first) = missing.first() {
        return Err(LinkError::UndefinedSymbol(first.clone()));
    }
    let refs: Vec<&LinkUnit> = units.iter().collect();
    let _ordered = topo_order(&refs)?;

    let (prepared, font_names) = prepare_assets(assets)?;

    // Assets are staged on the app frame: index 1 with a loader frame,
    // index 0 for a single-frame movie (same `frameN` rule as the ABC
    // names above; this string is only error context).
    let asset_frame_index = usize::from(bootstrap.loader_class.is_some());
    let frame_tag = frame_abc_name(asset_frame_index);
    // Asset Define* tags in MovieEncoder order (shared with single-frame),
    // then the content-dedup walk: identical art shared across symbols is
    // defined once (the cursor-sprite case from `Assets.swf`).
    let asset_tags = build_asset_tags(&prepared, assets, &font_names, &frame_tag)?;

    // Bindings → SymbolClass links in the reference `HashMap` walk order
    // and ExportAssets entries in asset (insertion) order (named
    // `DefineTag`s only — fonts are symbol-bound, never exported, per
    // `exportUnitOnFrame`). `SwfSymbol` exports carry the source symbol;
    // everything else exports under the dotted class name.
    let dotted = &asset_tags.symbol_names;
    let mut symbols: Vec<FlexSymbol> = Vec::new();
    // `bindings` is pushed once per asset in asset order, so slot ==
    // asset index lines up.
    for &slot in &symbol_class_order(dotted) {
        symbols.push(FlexSymbol {
            id: asset_tags.export_ids[slot].0,
            class_name: dotted[slot].clone(),
        });
    }
    // A symbol staged twice (styles `[Embed]` var plus its generated
    // embed class) binds once in `SymbolClass`.
    let mut seen_symbols: HashSet<(u16, String)> = HashSet::new();
    symbols.retain(|symbol| seen_symbols.insert((symbol.id, symbol.class_name.clone())));
    let exports: Vec<FlexExport> = asset_tags
        .export_list
        .iter()
        .map(|(id, name)| FlexExport {
            id: *id,
            name: name.clone(),
        })
        .collect();

    let (frames, top_level_class) = movie_frames(
        bootstrap,
        asset_tags.defines,
        exports,
        asset_tags.fonts,
        symbols,
    );

    let spec = FlexMovieSpec {
        config: FlexMovieConfig {
            swf_version: config.swf_version,
            width_px: config.width,
            height_px: config.height,
            frame_rate: config.frame_rate,
            background: config.background,
            use_network: config.use_network,
            debug: config.debug,
            advanced_telemetry: false,
            metadata: config.metadata_xml.is_some(),
            metadata_date: None,
            metadata_xml: config.metadata_xml.clone(),
            script_limits: config.script_limits,
            product_build: config.product_build,
            product_date: None,
            compress: config.compress,
        },
        top_level_class: Some(top_level_class),
        frames,
    };
    let mut buf = emit_movie(spec)?;
    if let Some(post) = post_link {
        post.run(&mut buf);
    }
    Ok(buf)
}
