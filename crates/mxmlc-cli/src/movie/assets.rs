use std::collections::{HashMap, HashSet};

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

/// Initial capacity Java gives the asset map that orders exported symbols:
/// `flex2.compiler.Assets.add` creates `new HashMap<String, AssetInfo>(4)`
/// (`Assets.java:42`). The JDK table starts at `tableSizeFor(4)` and grows
/// at the 0.75 load factor over the entries inserted.
const JAVA_ASSETS_INITIAL_CAPACITY: usize = 4;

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
/// Order: the cursor embed classes are exported as `SymbolClass` tags by
/// `SimpleMovie.exportUnitOnFrame`, which iterates the unit's `Assets`
/// map (`SimpleMovie.java:267-277`). Java builds that map with an explicit
/// initial capacity of 4 (`Assets.java:42`), and the JDK doubles its table
/// at the 0.75 load factor over the entries inserted — the generated
/// embed classes of the `_Styles` source (`StyleDef.vm:45-47`, recorded by
/// `EmbedUtil.java:119-127`), which are also the link's dependency names
/// (`CULinkable.java:42-47,124`). The bucket walk is therefore the JDK8
/// hash/spread order at `hashset_capacity_from(4, embed_classes.len())`.
fn wanted_cursor_symbols(
    linked: &HashSet<String>,
    bootstrap: &flex_linker::FlexBootstrap,
    styles_embed_classes: usize,
    has_styles: bool,
    derived: Option<Vec<String>>,
) -> Vec<String> {
    if bootstrap.loader_class.is_none() {
        // Single-frame apps bind no cursors.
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
    // Java's asset map starts at the `Assets.java:42` capacity and grows
    // over the generated embed classes, not over the cursor names staged
    // here (see the order note above).
    let capacity =
        flex_linker::hashset_capacity_from(JAVA_ASSETS_INITIAL_CAPACITY, styles_embed_classes);
    let ordered = flex_linker::hashset_order_with_capacity(names.clone(), capacity);
    ordered
        .into_iter()
        .map(|name| {
            let index = names.iter().position(|n| n == &name).unwrap_or(usize::MAX);
            wanted.get(index).cloned().unwrap_or_default()
        })
        .filter(|symbol| !symbol.is_empty())
        .collect()
}

/// `Assets.swf` named symbols whose generated `_class_embed_css_…` unit the
/// link carries (the `_Styles` kept-block embeds). Inclusion follows the
/// link closure (`SimpleMovie.java:267-283`, `EmbedUtil.java:119-127`),
/// never a literal symbol name. `None` when no generated units are present
/// (hermetic fixtures) — the legacy enumeration in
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
                // Java exports every asset whose DefineTag carries a name
                // (`SimpleMovie.java:267-283`; the name is set from
                // ExportAssets at `TagDecoder.java:491-492`). Whether a
                // symbol is staged is decided by the compiled link closure
                // (`EmbedUtil.java:119-127`), never by the literal name.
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
        // Java sizes the unit's `Assets` map from the `_Styles` source's
        // generated embed declarations (`EmbedUtil.java:119-127`,
        // `StyleDef.vm:45-47`, `Assets.java:42`). The port's reference set
        // is the dependency walk Java enqueues those declarations from
        // (`CULinkable.java:42-47,124`, `DependencyWalker.java:232-243`);
        // recorded embeds are the map's lower bound.
        let styles_embed_classes = units
            .iter()
            .filter(|unit| unit.name.contains("_Styles"))
            .map(|unit| unit.references.len().max(unit.embeds.len()))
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
        let wanted = wanted_cursor_symbols(
            &linked,
            bootstrap,
            styles_embed_classes,
            has_styles,
            derived,
        );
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
    for class in wanted_binary_classes(&linked) {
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
