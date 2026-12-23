//! Shared movie-link pipeline behind the `link_with_*` entry points.
use super::emit::emit_asset_tags;
use super::finalize::{finalize_asset_tags, fxg_top_ids, symbol_class_emit_order};
use super::prepare::{PreparedAsset, prepare_assets};
use super::topo::{topo_order, unresolved_symbols_with_framework};
use super::types::{
    EmbedAsset, LinkConfig, LinkError, LinkUnit, PostLink, format_symbol_class_name,
    minimal_abc_bytes,
};
use std::collections::HashSet;

/// Assembled asset payloads in `MovieEncoder` order: frame defines,
/// fonts (license included, right after its font; defined in the
/// references phase, before the exports tag), `ExportAssets` entries,
/// plus the `SymbolClass` id/name tables.
pub(super) struct AssetTags<'p> {
    pub(super) defines: Vec<swf::Tag<'p>>,
    pub(super) fonts: Vec<swf::Tag<'p>>,
    pub(super) export_list: Vec<(u16, String)>,
    pub(super) export_ids: Vec<(u16, Option<usize>)>,
    pub(super) symbol_names: Vec<String>,
}

/// Emit one asset block: temp-id tags → content-dedup walk → final ids,
/// fonts before `ExportAssets` in insertion order (Java frame order).
pub(super) fn build_asset_tags<'p>(
    prepared: &'p [PreparedAsset],
    assets: &'p [EmbedAsset],
    font_names: &'p [String],
    frame_tag: &str,
) -> Result<AssetTags<'p>, LinkError> {
    let mut next_id: u16 = 1;
    // SymbolClass entries: (character id, asset index) in asset order;
    // the caller reorders them into the reference `HashMap` walk order.
    let mut export_ids: Vec<(u16, Option<usize>)> = Vec::new();
    // `ExportAssets` entries in asset (insertion) order.
    let mut export_list: Vec<(u16, String)> = Vec::new();
    let mut grids: Vec<(u16, swf::Rectangle<swf::Twips>)> = Vec::new();
    let mut licenses: Vec<(u16, swf::Tag<'p>)> = Vec::new();
    let mut temp_tags: Vec<swf::Tag<'p>> = Vec::new();
    let mut extra_symbols: Vec<(u16, String, usize)> = Vec::new();
    // Dotted class names in asset order; frozen before tag emission so
    // `SymbolClass` borrows stay valid.
    let mut symbol_names: Vec<String> = assets
        .iter()
        .map(|a| format_symbol_class_name(&a.class_name))
        .collect();
    emit_asset_tags(
        prepared,
        assets,
        font_names,
        &mut temp_tags,
        &mut export_ids,
        &mut export_list,
        &mut grids,
        &mut licenses,
        &mut extra_symbols,
        &mut next_id,
    )?;
    // Additional symbol classes (FXG text wrappers) append after the
    // per-asset main entries in both parallel tables; the finalizer's
    // id rewrite and the caller's bucket walk treat them uniformly.
    for (id, name, asset_index) in extra_symbols {
        symbol_names.push(format_symbol_class_name(&name));
        export_ids.push((id, Some(asset_index)));
    }
    let exempt_tops = fxg_top_ids(&export_ids, prepared);
    let (defines, fonts) = finalize_asset_tags(
        &temp_tags,
        &mut export_ids,
        &mut export_list,
        grids,
        licenses,
        &exempt_tops,
        frame_tag,
    )?;
    // Exports form a name-keyed map in the reference (`Frame.exportDefs`):
    // a symbol staged twice (styles `[Embed]` var plus its generated
    // embed class) exports once.
    let mut seen_exports: HashSet<String> = HashSet::new();
    export_list.retain(|(_, name)| seen_exports.insert(name.clone()));
    Ok(AssetTags {
        defines,
        fonts,
        export_list,
        export_ids,
        symbol_names,
    })
}

/// Movie header + file attributes from the link config (mirrors the
/// `SimpleMovie` ctor reads: size, framerate, version, bgcolor, network).
fn build_header(config: &LinkConfig) -> (swf::Header, swf::FileAttributes) {
    let header = swf::Header {
        compression: if config.compress {
            swf::Compression::Zlib
        } else {
            swf::Compression::None
        },
        version: config.swf_version,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::from_pixels(f64::from(config.width)),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::from_pixels(f64::from(config.height)),
        },
        frame_rate: swf::Fixed8::from_f32(config.frame_rate),
        num_frames: 1,
    };
    let mut file_attrs = swf::FileAttributes::empty();
    if config.swf_version >= 9 {
        file_attrs |= swf::FileAttributes::IS_ACTION_SCRIPT_3;
    }
    if config.use_network {
        file_attrs |= swf::FileAttributes::USE_NETWORK_SANDBOX;
    }
    if config.metadata_xml.is_some() {
        file_attrs |= swf::FileAttributes::HAS_METADATA;
    }
    (header, file_attrs)
}

/// Framework ABCs (prerequisite order) then the compiled units' ABCs
/// (mirrors the `SimpleMovie`/`FlexMovie` frame export order; framework
/// scripts always link eager on the single frame).
fn emit_frame_abcs<'t>(
    tags: &mut Vec<swf::Tag<'t>>,
    framework: &'t [crate::FrameworkScript],
    ordered: &[&'t LinkUnit],
    abc_store: &'t [Vec<u8>],
    config: &LinkConfig,
) {
    // `SwfStr` borrows; script names live in `framework`/`units`, outliving
    // this call's returned bytes? No — `write_swf` serializes now, so short
    // borrows are fine.
    for script in framework {
        tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
            flags: swf::DoAbc2Flag::empty(),
            name: swf::SwfStr::from_utf8_str(script.script_name.as_str()),
            data: script.abc.as_slice(),
        }));
    }
    // Leak-free: `root` outlives tags; names borrow unit names.
    for (u, abc) in ordered.iter().zip(abc_store.iter()) {
        if u.name.starts_with("internal:") {
            continue; // mirrors `exportUnitOnFrame` internal-source skip
        }
        if crate::is_version_stamp(&u.name, &u.definitions) {
            continue; // version stamping lives in ProductInfo/Metadata
        }
        let lazy = config.lazy_init && !u.is_root;
        let flags = if lazy {
            swf::DoAbc2Flag::LAZY_INITIALIZE
        } else {
            swf::DoAbc2Flag::empty()
        };
        let data: &[u8] = if abc.is_empty() { &[] } else { abc.as_slice() };
        let name: &swf::SwfStr = swf::SwfStr::from_utf8_str(u.name.as_str());
        tags.push(swf::Tag::DoAbc2(swf::DoAbc2 { flags, name, data }));
    }
}

/// One `SymbolClass` for every embed in the reference `HashMap` walk order
/// (`SymbolClass.class2tag`), then the root (`MovieEncoder` writes
/// `topLevelClass` after the entries and, like the ABCs, after them).
/// SymbolClass is always present (even asset-free: the root-only link
/// of `basic-loader` carries it).
fn emit_symbol_class<'t>(
    tags: &mut Vec<swf::Tag<'t>>,
    symbol_names: &'t [String],
    export_ids: &[(u16, Option<usize>)],
    root: &'t str,
) {
    let order = symbol_class_emit_order(symbol_names);
    let links: Vec<swf::SymbolClassLink<'_>> = order
        .iter()
        .map(|&slot| {
            let (id, _) = export_ids[slot];
            swf::SymbolClassLink {
                id,
                class_name: swf::SwfStr::from_utf8_str(&symbol_names[slot]),
            }
        })
        .chain(std::iter::once(swf::SymbolClassLink {
            id: 0,
            class_name: swf::SwfStr::from_utf8_str(root),
        }))
        .collect();
    tags.push(swf::Tag::SymbolClass(links));
}

pub(super) fn link_movie<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    framework: &[crate::FrameworkScript],
    config: &LinkConfig,
    swc: Option<&ash_swc::SwcGroup>,
    externs: &HashSet<String, S>,
    post_link: Option<&dyn PostLink>,
    assets: &[EmbedAsset],
) -> Result<Vec<u8>, LinkError> {
    let missing = unresolved_symbols_with_framework(units, framework, swc, externs);
    if let Some(first) = missing.first() {
        return Err(LinkError::UndefinedSymbol(first.clone()));
    }
    let refs: Vec<&LinkUnit> = units.iter().collect();
    let ordered = topo_order(&refs)?;
    let (prepared, font_names) = prepare_assets(assets)?;

    let (header, file_attrs) = build_header(config);
    let (br, bg, bb) = config.background;

    // Owned ABC buffers (placeholder substitution) must outlive the tags.
    let mut abc_store: Vec<Vec<u8>> = Vec::new();
    for u in &ordered {
        if u.name.starts_with("internal:") {
            abc_store.push(Vec::new()); // placeholder, skipped below
        } else if u.abc.is_empty() {
            abc_store.push(minimal_abc_bytes());
        } else {
            abc_store.push(u.abc.clone());
        }
    }

    let root = format_symbol_class_name(&config.root_class);
    let mut tags: Vec<swf::Tag<'_>> = Vec::new();
    if config.swf_version >= 8 {
        tags.push(swf::Tag::FileAttributes(file_attrs));
    }
    // `SimpleMovie` ctor order: metadata + script limits before bgcolor.
    if let Some(xml) = config.metadata_xml.as_deref() {
        tags.push(swf::Tag::Metadata(swf::SwfStr::from_utf8_str(xml)));
    }
    if let Some((max_recursion, timeout)) = config.script_limits {
        tags.push(swf::Tag::ScriptLimits {
            max_recursion_depth: max_recursion,
            timeout_in_seconds: timeout,
        });
    }
    tags.push(swf::Tag::SetBackgroundColor(swf::Color {
        r: br,
        g: bg,
        b: bb,
        a: 255,
    }));
    // Mirrors `SimpleMovie` ctor: product 3 (Apache Flex), edition 6 (none),
    // major/minor/build from the version stamp (reference folds `_version`
    // stamping into `ProductInfo`, never into a real `DoABC2`).
    tags.push(swf::Tag::ProductInfo(swf::ProductInfo {
        product_id: crate::FLEX_PRODUCT_ID,
        edition: crate::FLEX_PRODUCT_EDITION,
        major_version: crate::FLEX_MAJOR_VERSION,
        minor_version: crate::FLEX_MINOR_VERSION,
        build_number: config.product_build,
        compilation_date: 0,
    }));
    if config.debug {
        // Java `TagEncoder`: `EnableDebugger2` + a random `DebugId` uuid.
        tags.push(swf::Tag::EnableDebugger2(swf::SwfStr::from_utf8_str(
            "NO-PASSWORD",
        )));
        tags.push(swf::Tag::DebugId(crate::debug_id()));
    }

    // --- asset Define* tags (temp ids, asset order) → dedup → final ---
    // Single-frame movie: assets stage on frame index 0 (`frame1` by the
    // `flex2/tools/PostLink.java:123` naming rule).
    let asset_frame_tag = crate::movie::frame_abc_name(0);
    let asset_tags = build_asset_tags(&prepared, assets, &font_names, &asset_frame_tag)?;
    for tag in asset_tags.defines {
        tags.push(tag);
    }

    // Fonts ride right after the defines, before `ExportAssets`:
    // symbol-bound fonts are defined during the references walk
    // (`Frame.getReferences` over `symbolClass.class2tag`), which
    // precedes the exports tag in `MovieEncoder`.
    for tag in asset_tags.fonts {
        tags.push(tag);
    }

    // `ExportAssets` in insertion order (`Frame.exportDefs` is an
    // `ArrayList`), between the defines and the ABCs (`MovieEncoder` order).
    if !asset_tags.export_list.is_empty() {
        let assets: Vec<swf::ExportedAsset<'_>> = asset_tags
            .export_list
            .iter()
            .map(|(id, name)| swf::ExportedAsset {
                id: *id,
                name: swf::SwfStr::from_utf8_str(name),
            })
            .collect();
        tags.push(swf::Tag::ExportAssets(assets));
    }

    emit_frame_abcs(&mut tags, framework, &ordered, &abc_store, config);
    emit_symbol_class(
        &mut tags,
        &asset_tags.symbol_names,
        &asset_tags.export_ids,
        &root,
    );
    tags.push(swf::Tag::ShowFrame);

    let mut buf = Vec::new();
    ash_swf::write::write_swf_java(&header, &tags, &mut buf)?;
    if let Some(post) = post_link {
        post.run(&mut buf);
    }
    Ok(buf)
}
