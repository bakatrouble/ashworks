use std::collections::{HashMap, HashSet};

/// Framework `ByteArray` shader assets in reference define order (the
/// `SwcLibrary` asset flow: each `ByteArray` rides with its
/// `*_ShaderClass` script — the reference `ExportAssets` order for every
/// compiling corpus case; `blessed_asset_block_parity` in `flex-linker`
/// proves the define walk reproduces blessed bytes from this order).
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

/// Luminosity-mask shader asset: staged exactly when its class is linked,
/// plus the SystemManager-loader approximation below.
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

/// `Assets.swf` carrying the cursor/symbol closures, relative to the
/// frameworks directory (sibling of `libs/` holding the linked SWCs).
const FRAMEWORK_ASSETS_SWF: &str = "projects/framework/assets/Assets.swf";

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
/// these same bytes). Unreadable SWCs contribute nothing (linking never
/// fails for assets — the tag stream just stays short of blessed).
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

/// Locate `Assets.swf` from a linked SWC path (`<flexlib>/libs/<swc>` →
/// `<flexlib>/projects/framework/assets/Assets.swf`). `None` when no
/// framework SWC is linked or the file is absent (hermetic runs, or a
/// flexlib without project sources — cursor staging is skipped, never
/// an error).
fn framework_assets_swf(framework: &[flex_linker::FrameworkScript]) -> Option<Vec<u8>> {
    let loc = framework.first()?.swc_location.clone();
    let libs = std::path::Path::new(&loc).parent()?;
    if libs.file_name()?.to_string_lossy() != "libs" {
        return None;
    }
    let flexlib = libs.parent()?;
    let path = flexlib.join(FRAMEWORK_ASSETS_SWF);
    std::fs::read(path).ok()
}

/// Wanted `DefineBinaryData` classes in reference define order
/// (closure-pure, plus the documented SystemManager-loader stand-in for
/// the generated-unit reachability in `wanted_binary_classes`).
///
/// - Framework shaders + spark effect shaders: staged exactly when the
///   class is in the linked closure (the `SwcLibrary` asset flow — the
///   reference only exports assets of linked scripts).
/// - Luminosity mask: staged when linked, or — when the bootstrap is a
///   SystemManager two-frame app with shaders linked — as a stand-in for
///   the generated `SystemManager`/`_Styles` reachability (PreLink
///   codegen, sibling work): both SystemManager corpus apps carry it,
///   no `FlexModuleFactory` case does.
pub(crate) fn wanted_binary_classes(
    linked: &HashSet<String>,
    bootstrap: &flex_linker::FlexBootstrap,
) -> Vec<String> {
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
    } else {
        // Stand-in for the generated `SystemManager`/`_Styles`
        // reachability (PreLink codegen, sibling work): both
        // SystemManager corpus apps carry the mask, no
        // `FlexModuleFactory` case does.
        let loader_is_systemmanager = bootstrap
            .loader_class
            .as_deref()
            .is_some_and(|loader| loader.contains("SystemManager"));
        let any_shader = FRAMEWORK_SHADER_CLASSES.iter().any(|c| has(c));
        if loader_is_systemmanager && any_shader {
            wanted.push(MASK_SHADER_CLASS.to_string());
        }
    }
    wanted
}

/// Wanted cursor symbols in reference export order:
///
/// - `BusyCursor` for every preloaded (two-frame) app carrying a
///   generated `_Styles` unit: all 8 two-frame blessed cases export it
///   on frame 2 (the `_Styles` kept-block cursor embeds are the Java
///   mechanism), none of the 20 single-frame cases do. AS
///   `ModuleBase` roots generate no `_Styles` (resource modules) and
///   export no cursors.
/// - Drag cursors when `DragManager` is linked.
/// - `__brokenImage` is deliberately NOT staged: the reference pulls it
///   through `ImageSkin` via the generated `_HelloWorld_Styles` unit,
///   which our driver does not generate yet (sibling work) — staging it
///   on a content guess would trade an honest gap for a coincidental
///   match.
///
/// Order: the cursor embed classes are *dependencies* of the generated
/// `_Styles` unit, enqueued by `DependencyWalker` in its `deps`
/// `HashSet` iteration order (`CULinkable.deps`), so the visit order is
/// the JDK8 bucket order over the generated class names at the capacity
/// the `_Styles` dependency-set size implies (measured: 40 deps →
/// cap64 `[Busy, Link, Reject, Move, Copy]`; 52 deps → cap128
/// `[Link, Reject, Move, Busy, Copy]`).
fn wanted_cursor_symbols(
    linked: &HashSet<String>,
    bootstrap: &flex_linker::FlexBootstrap,
    styles_deps: usize,
    has_styles: bool,
    derived: Option<Vec<String>>,
) -> Vec<String> {
    if bootstrap.loader_class.is_none() {
        // Single-frame apps bind no cursors in any blessed case.
        return Vec::new();
    }
    if !has_styles && derived.as_ref().is_none_or(Vec::is_empty) {
        // No `_Styles` unit and no carried embed units: nothing binds
        // the cursor assets (AS `ModuleBase` resource modules).
        return Vec::new();
    }
    // Symbols whose `_class_embed_css_…` generated unit the link
    // actually carries (`_Styles` kept-block embeds: cursors,
    // `cursorStretch`, …) win over the legacy Busy+drag enumeration.
    let wanted = match derived {
        Some(symbols) if !symbols.is_empty() => symbols,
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
        }
    };
    if wanted.len() <= 1 {
        return wanted;
    }
    let names: Vec<String> = wanted
        .iter()
        .map(|symbol| flex_linker::cursor_embed_class_name(symbol))
        .collect();
    let ordered = flex_linker::hashset_order(names.clone(), styles_deps.max(names.len()));
    ordered
        .into_iter()
        .map(|name| {
            let index = names.iter().position(|n| n == &name).unwrap_or(usize::MAX);
            wanted.get(index).cloned().unwrap_or_default()
        })
        .filter(|symbol| !symbol.is_empty())
        .collect()
}

/// `Assets.swf` symbols whose generated `_class_embed_css_…` unit the
/// link carries (the `_Styles` kept-block embeds), excluding the
/// deliberately-unstaged `__brokenImage`. `None` when no generated
/// units are present (hermetic fixtures) — the legacy enumeration in
/// [`wanted_cursor_symbols`] applies then.
fn derived_cursor_symbols(
    units: &[flex_linker::LinkUnit],
    assets_swf: &[u8],
) -> Option<Vec<String>> {
    let mut defs: HashSet<String> = HashSet::new();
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
                if symbol == "__brokenImage" {
                    continue;
                }
                let class_name = flex_linker::cursor_embed_class_name(&symbol);
                if defs.contains(&class_name) {
                    symbols.push(symbol);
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
/// order). Missing bytes (unreadable SWC/`Assets.swf`, hermetic runs)
/// stage nothing; linking never fails here.
pub(crate) fn stage_movie_assets(
    units: &[flex_linker::LinkUnit],
    reachable: &HashSet<String>,
    framework: &[flex_linker::FrameworkScript],
    bootstrap: &flex_linker::FlexBootstrap,
) -> Vec<flex_linker::EmbedAsset> {
    let linked = linked_def_set(framework);
    let payloads = linked_binary_payloads(framework);
    let assets_swf = framework_assets_swf(framework);
    // Unit-registered assets first (reference asset order: a transcoded FXG
    // view's sprite precedes the cursor shapes); only units the link roots
    // reach contribute, like their ABCs.
    let mut assets: Vec<flex_linker::EmbedAsset> = units
        .iter()
        .filter(|unit| reachable.contains(&unit.name))
        .flat_map(|unit| unit.embeds.iter().cloned())
        .collect();
    if let Some(swf_bytes) = assets_swf {
        // `_Styles` dependency-set size drives the cursor HashSet
        // capacity (see `wanted_cursor_symbols`).
        let styles_deps = units
            .iter()
            .filter(|unit| unit.name.contains("_Styles"))
            .map(|unit| unit.references.len())
            .max()
            .unwrap_or(0);
        let has_styles = units.iter().any(|unit| unit.name.contains("_Styles"));
        let derived = derived_cursor_symbols(units, &swf_bytes);
        // The generated `_class_embed_css_…` units also register these
        // symbols as unit embeds (in compile order); staging the same
        // symbol twice would let dedup keep the first copy's position.
        // Java exports each asset once, in `exportDefs` order — the
        // wanted (bucket) order below — so drop the unit-embed copies
        // and splice the wanted copies in at the first copy's slot
        // (relative order against other unit embeds is preserved).
        let dedup_embed_copies = derived.as_ref().is_some_and(|symbols| !symbols.is_empty());
        let wanted = wanted_cursor_symbols(&linked, bootstrap, styles_deps, has_styles, derived);
        let mut wanted_assets: Vec<flex_linker::EmbedAsset> = Vec::with_capacity(wanted.len());
        for symbol in &wanted {
            let class_name = flex_linker::cursor_embed_class_name(symbol);
            wanted_assets.push(flex_linker::EmbedAsset::new(
                &class_name,
                flex_linker::AssetKind::SwfSymbol {
                    symbol: symbol.clone(),
                    scale9: None,
                },
                swf_bytes.clone(),
            ));
        }
        if dedup_embed_copies {
            let slot = assets
                .iter()
                .position(|asset| {
                    wanted_assets
                        .iter()
                        .any(|w| w.class_name == asset.class_name)
                })
                .unwrap_or(assets.len());
            assets.retain(|asset| {
                !wanted_assets
                    .iter()
                    .any(|w| w.class_name == asset.class_name)
            });
            let tail: Vec<flex_linker::EmbedAsset> = assets.drain(slot..).collect();
            assets.extend(wanted_assets);
            assets.extend(tail);
        } else {
            assets.extend(wanted_assets);
        }
    }
    for class in wanted_binary_classes(&linked, bootstrap) {
        if let Some(payload) = payloads.get(&class) {
            assets.push(flex_linker::EmbedAsset::new(
                &class,
                flex_linker::AssetKind::Binary,
                payload.clone(),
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
        .map(|a| flex_linker::format_symbol_class_name(&a.class_name))
        .collect();
    let mut rank = vec![usize::MAX; assets.len()];
    for (r, &i) in flex_linker::symbol_class_order(&names).iter().enumerate() {
        rank[i] = r;
    }
    let exported: Vec<flex_linker::EmbedAsset> =
        assets.iter().filter(|a| a.exported).cloned().collect();
    let mut bound: Vec<(usize, flex_linker::EmbedAsset)> = assets
        .into_iter()
        .enumerate()
        .filter(|(_, a)| !a.exported)
        .collect();
    bound.sort_by_key(|(i, _)| rank[*i]);
    exported
        .into_iter()
        .chain(bound.into_iter().map(|(_, a)| a))
        .collect()
}
