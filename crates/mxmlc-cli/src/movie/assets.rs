use std::collections::{HashMap, HashSet};

use crate::staging::FrameEntry;

use super::assets_resolved::{assets_swf_resolved_source, framework_assets_swf};
use super::frame_claims::{binary_asset_frame, claim_frame_scripts};

/// Owning frame of a staged asset: `SimpleMovie.exportUnitOnFrame`
/// exports each unit's assets on the frame whose `DependencyWalker`
/// traverse visits it (`FlexMovie.java:219-229`) — loader-chain units
/// on the loader frame, app units and the `_Styles` cursor symbols on
/// the app frame, framework scripts claimed by a `-frames.frame`
/// entry on that extra frame.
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

/// Framework `ByteArray` shader assets in reference define order (the
/// `SwcLibrary` asset flow: each `ByteArray` rides with its `*_ShaderClass`
/// script, which sets the `ExportAssets` order).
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

/// Luminosity-mask shader asset: staged iff its class is in the linked
/// closure. The reference linker emits a `DefineBinaryData` for a shader
/// class only when that script is reachable from the frame roots
/// (`FlexMovie.java:218-248` traverses `frameClasses`,
/// `SimpleMovie.java:258-284` exports each linked unit's assets). It
/// becomes reachable through `spark.utils.MaskUtil` and
/// `spark.components.supportClasses.GroupBase`, which instantiate
/// `LuminosityMaskShader` (`MaskUtil.as:30,161-162`,
/// `GroupBase.as:41,1282`); its catalog script then pulls in the
/// `_ShaderClass` binary. No loader-class or theme-shader test is needed.
const MASK_SHADER_CLASS: &str = "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass";

/// Spark effect shader assets (reference export order: wipes, then crossfade).
const WIPE_SHADER_CLASSES: [&str; 4] = [
    "spark.effects.Wipe_WipeLeftShaderClass",
    "spark.effects.Wipe_WipeDownShaderClass",
    "spark.effects.Wipe_WipeUpShaderClass",
    "spark.effects.Wipe_WipeRightShaderClass",
];
const CROSSFADE_SHADER_CLASS: &str = "spark.effects.CrossFade_CrossFadeShaderClass";

/// Cursor symbols the reference exports for preloaded/style-module frames
/// (reference export order — the generated `_*_Styles` unit order, echoed
/// here because that codegen is sibling work).
const BUSY_CURSOR_SYMBOL: &str = "mx.skins.cursor.BusyCursor";
const DRAG_CURSOR_SYMBOLS: [&str; 4] = [
    "mx.skins.cursor.DragLink",
    "mx.skins.cursor.DragReject",
    "mx.skins.cursor.DragMove",
    "mx.skins.cursor.DragCopy",
];

/// Linked definitions with both QName folds (catalog ids are colon-form,
/// units may be dot-form — same folding as the duplicate check above).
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

/// Binary-asset payloads reachable from the linked SWCs: class name →
/// verbatim `DefineBinaryData` payload via each SWC's own `SymbolClass`
/// (first SWC wins — mirrors the catalog winner; the reference links
/// these same bytes). Unreadable SWCs contribute nothing: linking never
/// fails for assets.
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

/// Wanted `DefineBinaryData` classes in reference define order.
///
/// Every shader binary is staged by one rule: its class is in the linked
/// closure. The reference linker walks the frame roots
/// (`FlexMovie.java:218-248`) and exports the assets of each visited unit
/// (`SimpleMovie.java:258-284` — `frame.addSymbolClass` /
/// `frame.addExport`), so a `DefineBinaryData` exists only for a script
/// that is actually linked. The port's `linked` set is that closure, and
/// it already reaches `LuminosityMaskShader_ShaderClass` whenever a Spark
/// masking class is linked: `spark.utils.MaskUtil` and
/// `spark.components.supportClasses.GroupBase` instantiate
/// `LuminosityMaskShader` (`MaskUtil.as:30,161-162`,
/// `GroupBase.as:41,1282`). No loader-class or sibling-theme-shader
/// shortcut is needed — the closure is the whole rule.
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
/// Order: recorded order (batch 1 of `plan-parity-phaseout.md`) — the
/// legacy enumeration order, or `Assets.swf` export order for derived
/// symbols. Symbol export order is incidental; membership is the rule.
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

/// `Assets.swf` named symbols whose generated embed class the link
/// carries, as `(symbol, embed class)` pairs: the `_Styles`
/// kept-block `_class_embed_css_…` embeds (local units) and the
/// framework mxml embeds (`<Owner>__embed_mxml_Assets_swf__…`
/// scripts in linked SWCs, e.g. `ImageSkin`'s `__brokenImage`).
/// Inclusion follows the compiled link closure
/// (`SimpleMovie.java:267-283`, `EmbedUtil.java:119-127`), never a
/// literal symbol name. `None` when no generated units are present
/// (hermetic fixtures) — the legacy enumeration in
/// [`wanted_cursor_symbols`] applies then.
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
/// [`wanted_binary_classes`] / [`wanted_cursor_symbols`] for the rules):
/// unit embeds, cursor `SwfSymbol` closures, then `DefineBinaryData`
/// payloads, stable-partitioned exported-first (`Frame.getReferences`
/// order). Each asset carries its owning frame (the reference exports
/// each unit's assets on the frame whose traverse visits it,
/// `SimpleMovie.exportUnitOnFrame` from `FlexMovie.java:219-229`):
/// loader-claimed units and loader-claimed shader scripts on the
/// loader frame (the splash-screen embed rides the generated loader
/// unit), `_Styles` cursor symbols and remaining scripts on the app
/// frame, scripts claimed by `-frames.frame` entries on their extra
/// frames. Missing bytes (unreadable SWC/`Assets.swf`, hermetic runs)
/// stage nothing; linking never fails here.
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
    // Unit-registered assets first (reference asset order: a transcoded FXG
    // view's sprite precedes the cursor shapes); only units the link roots
    // reach contribute, like their ABCs.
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
        // The generated `_class_embed_css_…` units also register these
        // symbols as unit embeds (in compile order); staging the same
        // symbol twice would let dedup keep the first copy's position.
        // Each asset exports once, in wanted order — so drop the
        // unit-embed copies and splice the wanted copies in at the
        // first copy's slot (relative order against other unit embeds
        // is preserved).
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
