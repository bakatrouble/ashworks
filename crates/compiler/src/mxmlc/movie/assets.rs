use std::collections::{HashMap, HashSet};

use crate::mxmlc::staging::FrameEntry;

use super::assets_resolved::{assets_swf_resolved_source, framework_assets_swf};
use super::frame_claims::{binary_asset_frame, claim_frame_scripts};

/// Owning frame of a staged asset (`SimpleMovie.exportUnitOnFrame`,
/// `FlexMovie.java:219-229`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetFrame {
    Loader,
    App,
    Extra(usize),
}

impl AssetFrame {
    /// Movie frame slot (loader, then app, then extras in order).
    pub(crate) fn slot(self, has_loader: bool) -> usize {
        match (self, has_loader) {
            (AssetFrame::Loader, _) | (AssetFrame::App, false) => 0,
            (AssetFrame::App, true) => 1,
            (AssetFrame::Extra(index), true) => 2 + index,
            (AssetFrame::Extra(index), false) => 1 + index,
        }
    }
}

/// Framework `ByteArray` shader asset classes staged when linked
/// (the `SwcLibrary` asset flow: each `ByteArray` rides with its
/// `*_ShaderClass` script). Membership is this enumeration intersected
/// with the compiled link closure; define/export order is the owning
/// script's `DependencyWalker` visit position, applied by
/// `asset_order::sort_staged_assets_by_walker` below.
const FRAMEWORK_SHADER_CLASSES: [&str; 8] = [
    "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
    "mx.graphics.shaderClasses.SaturationShader_ShaderClass",
    "mx.graphics.shaderClasses.SoftLightShader_ShaderClass",
    "mx.graphics.shaderClasses.ColorDodgeShader_ShaderClass",
    "mx.graphics.shaderClasses.ExclusionShader_ShaderClass",
    "mx.graphics.shaderClasses.ColorShader_ShaderClass",
    "mx.graphics.shaderClasses.HueShader_ShaderClass",
    "mx.graphics.shaderClasses.ColorBurnShader_ShaderClass",
];

/// Luminosity-mask shader asset: staged iff reachable from frame roots
/// (`FlexMovie.java:218-248`, `SimpleMovie.java:258-284`).
const MASK_SHADER_CLASS: &str = "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass";

/// Spark effect shader assets (staged order only; walker position
/// decides the emitted order).
const WIPE_SHADER_CLASSES: [&str; 4] = [
    "spark.effects.Wipe_WipeLeftShaderClass",
    "spark.effects.Wipe_WipeDownShaderClass",
    "spark.effects.Wipe_WipeUpShaderClass",
    "spark.effects.Wipe_WipeRightShaderClass",
];
const CROSSFADE_SHADER_CLASS: &str = "spark.effects.CrossFade_CrossFadeShaderClass";

/// Cursor symbols for preloaded/style-module frames (generated
/// `_*_Styles` export order).
const BUSY_CURSOR_SYMBOL: &str = "mx.skins.cursor.BusyCursor";
const DRAG_CURSOR_SYMBOLS: [&str; 4] = [
    "mx.skins.cursor.DragLink",
    "mx.skins.cursor.DragReject",
    "mx.skins.cursor.DragMove",
    "mx.skins.cursor.DragCopy",
];

/// Linked definitions with both QName folds (colon- and dot-form).
fn linked_def_set(framework: &[flex_linker::FrameworkScript]) -> HashSet<String> {
    let mut set = HashSet::new();
    for script in framework {
        for def in &script.defs {
            set.insert(def.clone());
            set.insert(def.replace(':', "."));
            set.insert(def.replace('.', ":"));
        }
    }
    set
}

/// Binary-asset payloads reachable from the linked SWCs (class →
/// `DefineBinaryData` payload; first SWC wins).
fn linked_binary_payloads(framework: &[flex_linker::FrameworkScript]) -> HashMap<String, Vec<u8>> {
    let mut payloads = HashMap::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for script in framework {
        if !seen.insert(script.swc_location.as_str()) {
            continue;
        }
        if let Ok(map) =
            flex_linker::swc_binary_asset_map(std::path::Path::new(&script.swc_location))
        {
            for (class, bytes) in map {
                payloads.entry(class).or_insert(bytes);
            }
        }
    }
    payloads
}

/// Wanted `DefineBinaryData` classes (membership only; define order
/// is the owning script's walker position, applied at staging).
/// Rule: staged iff the class is in the linked closure — the
/// reference exports only visited units' assets
/// (`FlexMovie.java:218-248`, `SimpleMovie.java:258-284`), and the
/// closure already reaches `LuminosityMaskShader_ShaderClass` via
/// `spark.utils.MaskUtil` / `GroupBase` (`MaskUtil.as:30,161-162`,
/// `GroupBase.as:41,1282`). No loader/shortcut rule is needed.
pub(crate) fn wanted_binary_classes(linked: &HashSet<String>) -> Vec<String> {
    let has = |class: &str| linked.contains(class);
    let mut wanted = Vec::new();
    for class in FRAMEWORK_SHADER_CLASSES {
        if has(class) {
            wanted.push(class.to_string());
        }
    }
    for class in WIPE_SHADER_CLASSES {
        if has(class) {
            wanted.push(class.to_string());
        }
    }
    if has(CROSSFADE_SHADER_CLASS) {
        wanted.push(CROSSFADE_SHADER_CLASS.to_string());
    }
    if has(MASK_SHADER_CLASS) {
        wanted.push(MASK_SHADER_CLASS.to_string());
    }
    wanted
}

/// Wanted cursor symbols in reference export order:
///
/// - `BusyCursor` for every preloaded (two-frame) app carrying a
///   generated `_Styles` unit: its kept-block cursor embeds are exported
///   on frame 2. AS `ModuleBase` roots generate no `_Styles` (resource
///   modules) and export no cursors.
/// - Drag cursors when `DragManager` is linked.
/// - Any named `Assets.swf` symbol whose generated embed class is in the
///   link closure is exported by the same rule (`SimpleMovie.java:267-283`);
///   no symbol is excluded by its literal name.
///
/// Staging order here is legacy enumeration / `Assets.swf` export
/// order; emitted order is the owning unit's walker position
/// (`asset_order`): CSS embed classes are own units visited from
/// the `_Styles` dependency set, mxml carriers ride their script.
fn wanted_cursor_symbols(
    linked: &HashSet<String>,
    bootstrap: &flex_linker::FlexBootstrap,
    has_styles: bool,
    derived: Option<Vec<(String, String)>>,
    resolved_source: &str,
) -> Vec<(String, String)> {
    if bootstrap.loader_class.is_none() {
        // Single-frame apps bind no cursors.
        return Vec::new();
    }
    if !has_styles && derived.as_ref().is_none_or(Vec::is_empty) {
        // No `_Styles` unit and no carried embed units: nothing binds
        // the cursor assets (AS `ModuleBase` resource modules).
        return Vec::new();
    }
    // Symbols whose generated embed class the link actually carries
    // (`_Styles` kept-block embeds: cursors, `cursorStretch`, …, and
    // framework mxml embeds such as `ImageSkin`'s `__brokenImage`)
    // win over the legacy Busy+drag enumeration.
    match derived {
        Some(pairs) if !pairs.is_empty() => pairs,
        _ => {
            let drag = linked.contains("mx.managers:DragManager")
                || linked.contains("mx.managers.DragManager");
            let mut wanted = vec![BUSY_CURSOR_SYMBOL.to_string()];
            if drag {
                wanted.extend(
                    DRAG_CURSOR_SYMBOLS
                        .iter()
                        .map(std::string::ToString::to_string),
                );
            }
            wanted
                .into_iter()
                .map(|symbol| {
                    let class_name = flex_linker::cursor_embed_class_name(&symbol, resolved_source);
                    (symbol, class_name)
                })
                .collect()
        }
    }
}

/// `Assets.swf` symbols whose embed class the link carries, as
/// `(symbol, embed class)` pairs (`SimpleMovie.java:267-283`).
fn derived_cursor_symbols(
    units: &[flex_linker::LinkUnit],
    linked: &HashSet<String>,
    assets_swf: &[u8],
    resolved_source: &str,
) -> Option<Vec<(String, String)>> {
    let mut defs: HashSet<String> = linked.clone();
    for unit in units {
        for def in &unit.definitions {
            defs.insert(def.clone());
            defs.insert(def.replace(':', "."));
            defs.insert(def.replace('.', ":"));
        }
    }
    let buf = swf::decompress_swf(assets_swf).ok()?;
    let movie = swf::parse_swf(&buf).ok()?;
    let mut symbols = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::ExportAssets(exports) = tag {
            for export in exports {
                let symbol = export.name.to_string_lossy(swf::UTF_8);
                // Java exports every asset whose DefineTag carries a name
                // (`SimpleMovie.java:267-283`; the name is set from
                // ExportAssets at `TagDecoder.java:491-492`). Whether a
                // symbol is staged is decided by the compiled link closure
                // (`EmbedUtil.java:119-127`), never by the literal name.
                let css_class = flex_linker::cursor_embed_class_name(&symbol, resolved_source);
                if defs.contains(&css_class) {
                    symbols.push((symbol, css_class));
                    continue;
                }
                // Framework mxml embed: the owner class's `@Embed`
                // carrier mangling (`AtEmbed.createMangledName`
                // scrub, `AtEmbed.java:353-398`) puts
                // `__embed_mxml_Assets_swf_<scrubbed symbol>_<hash>`
                // in the generated class name the SWC script defines.
                let scrubbed: String = symbol
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let needle = format!("__embed_mxml_Assets_swf_{scrubbed}_");
                let mut hits: Vec<&String> = defs
                    .iter()
                    .filter(|def| {
                        def.split_once(&needle).is_some_and(|(_, tail)| {
                            !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
                        })
                    })
                    .collect();
                hits.sort();
                if let Some(hit) = hits.first() {
                    symbols.push((symbol, hit.replace(':', ".")));
                }
            }
        }
    }
    if symbols.is_empty() {
        None
    } else {
        Some(symbols)
    }
}

/// Stage the movie asset block from the linked closure (see
/// [`wanted_binary_classes`] / [`wanted_cursor_symbols`]): unit
/// embeds, cursor closures, then `DefineBinaryData` payloads,
/// stable-sorted by owning-unit walker position (`asset_order`)
/// and stable-partitioned exported-first (`Frame.getReferences`).
/// Owning frames follow the traverse (`FlexMovie.java:219-229`):
/// loader-claimed units/scripts on the loader frame, `_Styles`
/// cursors and the rest on the app frame, `-frames.frame` scripts
/// on their extra frames. Missing bytes stage nothing.
#[expect(
    clippy::too_many_lines,
    reason = "one staging pipeline: unit embeds, cursor splice, binaries, walker sort, exported-first partition"
)]
pub(crate) fn stage_movie_assets(
    units: &[flex_linker::LinkUnit],
    reachable: &HashSet<String>,
    framework: &[flex_linker::FrameworkScript],
    bootstrap: &flex_linker::FlexBootstrap,
    extra_frames: &[FrameEntry],
) -> Vec<(flex_linker::EmbedAsset, AssetFrame)> {
    let linked = linked_def_set(framework);
    let payloads = linked_binary_payloads(framework);
    let assets_swf = framework_assets_swf(framework);
    let (loader_scripts, loader_units) = match &bootstrap.loader_class {
        Some(loader) => flex_linker::loader_frame_claims(units, framework, loader),
        None => (Vec::new(), Vec::new()),
    };
    let loader_unit_set: HashSet<usize> = loader_units.iter().copied().collect();
    let loader_script_set: HashSet<usize> = loader_scripts.iter().copied().collect();
    let (extra_claimed, _claimed) =
        claim_frame_scripts(framework, extra_frames, loader_script_set.clone());
    // Unit-registered assets first; only link-reached units contribute.
    let mut assets: Vec<(flex_linker::EmbedAsset, AssetFrame)> = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        if !reachable.contains(&unit.name) {
            continue;
        }
        let frame = if loader_unit_set.contains(&index) {
            AssetFrame::Loader
        } else {
            AssetFrame::App
        };
        assets.extend(unit.embeds.iter().cloned().map(|asset| (asset, frame)));
    }
    if let (Some(swf_bytes), Some(resolved_source)) =
        (assets_swf, assets_swf_resolved_source(framework))
    {
        let has_styles = units.iter().any(|unit| unit.name.contains("_Styles"));
        let derived = derived_cursor_symbols(units, &linked, &swf_bytes, &resolved_source);
        // Drop unit-embed copies; splice wanted copies at first slot.
        let dedup_embed_copies = derived.as_ref().is_some_and(|symbols| !symbols.is_empty());
        let wanted =
            wanted_cursor_symbols(&linked, bootstrap, has_styles, derived, &resolved_source);
        let mut wanted_assets: Vec<(flex_linker::EmbedAsset, AssetFrame)> =
            Vec::with_capacity(wanted.len());
        for (symbol, class_name) in &wanted {
            // Cursor symbols ride the generated `_Styles` unit, which
            // exports on the app frame.
            wanted_assets.push((
                flex_linker::EmbedAsset::new(
                    class_name,
                    flex_linker::AssetKind::SwfSymbol {
                        symbol: symbol.clone(),
                        scale9: None,
                    },
                    swf_bytes.clone(),
                ),
                AssetFrame::App,
            ));
        }
        if dedup_embed_copies {
            let slot = assets
                .iter()
                .position(|(asset, _)| {
                    wanted_assets
                        .iter()
                        .any(|(w, _)| w.class_name == asset.class_name)
                })
                .unwrap_or(assets.len());
            assets.retain(|(asset, _)| {
                !wanted_assets
                    .iter()
                    .any(|(w, _)| w.class_name == asset.class_name)
            });
            let tail: Vec<(flex_linker::EmbedAsset, AssetFrame)> = assets.drain(slot..).collect();
            assets.extend(wanted_assets);
            assets.extend(tail);
        } else {
            assets.extend(wanted_assets);
        }
    }
    for class in wanted_binary_classes(&linked) {
        if let Some(payload) = payloads.get(&class) {
            let frame = binary_asset_frame(framework, &class, &loader_script_set, &extra_claimed);
            assets.push((
                flex_linker::EmbedAsset::new(
                    &class,
                    flex_linker::AssetKind::Binary,
                    payload.clone(),
                ),
                frame,
            ));
        }
    }
    // Exports define in owning-unit walker visit order
    // (`Frame.addExport`, `Frame.java:115-123`): stable-sort first.
    super::asset_order::sort_staged_assets_by_walker(
        &mut assets,
        units,
        framework,
        bootstrap,
        &loader_scripts,
        &loader_units,
    );
    // `Frame.getReferences` defines every exported (`tag.name != null`)
    // asset before the symbol-bound-only ones (`class2tag` walk), so the
    // staged order is a stable exported-first partition: cursor shapes
    // and shader binaries precede bound-only bitmaps/fonts from app
    // units, matching the reference define walk. Within the bound-only
    // group the walk follows the `class2tag` HashMap bucket order over
    // all bound class names (the same order `SymbolClass` emits).
    let names: Vec<String> = assets
        .iter()
        .map(|(a, _)| flex_linker::format_symbol_class_name(&a.class_name))
        .collect();
    let mut rank = vec![usize::MAX; assets.len()];
    for (r, &i) in flex_linker::symbol_class_order(&names).iter().enumerate() {
        rank[i] = r;
    }
    let exported: Vec<(flex_linker::EmbedAsset, AssetFrame)> =
        assets.iter().filter(|(a, _)| a.exported).cloned().collect();
    let mut bound: Vec<(usize, (flex_linker::EmbedAsset, AssetFrame))> = assets
        .into_iter()
        .enumerate()
        .filter(|(_, (a, _))| !a.exported)
        .collect();
    bound.sort_by_key(|(i, _)| rank[*i]);
    exported
        .into_iter()
        .chain(bound.into_iter().map(|(_, a)| a))
        .collect()
}
