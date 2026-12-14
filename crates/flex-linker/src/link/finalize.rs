//! `link::finalize`: split from `link.rs`.
use super::prepare::PreparedAsset;
use super::types::{AssetError, LinkError};
use flex_media::{class_embed_css_name, hashmap_iteration_order, hashmap_iteration_order_sized};
use std::collections::HashMap;

/// `SymbolClass` link order: the reference walks
/// `SymbolClass.class2tag`, a `HashMap`, so links follow the JDK bucket
/// order over the asset class names in insertion order (root appended
/// separately by the caller, like `MovieEncoder` writes `topLevelClass`
/// after the entries).
#[must_use]
pub fn symbol_class_order(class_names: &[String]) -> Vec<usize> {
    hashmap_iteration_order(class_names)
}

/// Emit-stage walk (`MovieEncoder` `putAll` into a fresh sized map):
/// insertion = frame-map walk order, initial capacity
/// `tableSizeFor((int)(size / 0.75))`. Indices into `frame_walked_names`
/// (already in [`symbol_class_order`] order).
#[must_use]
pub fn symbol_class_emit_walk(frame_walked_names: &[String]) -> Vec<usize> {
    let initial = (frame_walked_names.len() * 4) / 3;
    hashmap_iteration_order_sized(frame_walked_names, initial.max(1))
}

/// Full `SymbolClass` emission order from asset-order class names:
/// frame `class2tag` walk, then the emit-stage `putAll` walk.
#[must_use]
pub fn symbol_class_emit_order(class_names: &[String]) -> Vec<usize> {
    let frame = symbol_class_order(class_names);
    let walked: Vec<String> = frame.iter().map(|&i| class_names[i].clone()).collect();
    symbol_class_emit_walk(&walked)
        .into_iter()
        .map(|i| frame[i])
        .collect()
}

/// Per-unit `Assets` iteration order for CSS embeds (`_class_embed_css_*`
/// class names in generated-var order), mirroring the reference
/// composition upstream of `SymbolClass.class2tag`:
///
/// The reference `StyleModule`/`StyleDefList.getAtEmbeds()` propName
/// `HashSet` walk (level 0) is already reflected in the payload's
/// generated-var order, so it must not be applied again here (doing so
/// double-applies the walk and reorders framework `_Styles` assets.
/// The remaining reference levels are:
///
/// 1. `EmbedData.class2params` — a default-capacity `HashMap` keyed by
///    class name, whose walk order is the `EmbedUtil.transcode` call
///    order.
/// 2. `Assets` — a `HashMap(4)` keyed by class name (the per-unit asset
///    map the linker exports from).
///
/// The caller applies [`symbol_class_order`] afterwards for the
/// frame-global `class2tag` walk (its capacity follows the frame's
/// total entry count).
#[must_use]
pub fn css_embed_asset_order(class_names: &[String]) -> Vec<usize> {
    fn compose(order: &[usize], step: &[usize]) -> Vec<usize> {
        step.iter().map(|&i| order[i]).collect()
    }
    // Level 1: class2params HashMap (default capacity), insertion in
    // generated-var order.
    let level1 = hashmap_iteration_order(class_names);
    // Level 2: Assets HashMap(4), insertion in transcode (level-1) order.
    let level2_keys: Vec<String> = level1.iter().map(|&i| class_names[i].clone()).collect();
    compose(&level1, &hashmap_iteration_order_sized(&level2_keys, 4))
}

/// `SymbolClass`-bound class name for an `Assets.swf` cursor/symbol
/// export (mirrors the generated `_class_embed_css_*` names the
/// reference `SymbolClass` binds: `flex_media::class_embed_css_name`).
///
/// `resolved_source` is the `AtEmbed` resolved name for the
/// `Assets.swf` embed (`resolvedFile.getName()` with `'\'` -> `'/'`,
/// `AtEmbed.java:484-488`): for the stock SDK the `VirtualZipFile` name
/// `<framework.swc path>$Assets.swf` (`VirtualZipFile.java:187-188`).
/// The hash segment is `java_string_hash(resolved_source)`
/// (`AtEmbed.java:210-213`), never a pinned constant.
///
/// `pub` so the CLI movie path can stage cursor symbols without depending
/// on `flex-media` directly.
#[must_use]
pub fn cursor_embed_class_name(symbol: &str, resolved_source: &str) -> String {
    class_embed_css_name("Assets.swf", symbol, resolved_source)
}

/// Whether the SWC zip at `path` carries `entry`. Unreadable archives
/// carry nothing: callers probing for a resolved asset never fail for
/// a missing entry (`pub` for the CLI movie path, which mirrors the
/// Java `PathResolver` archive search for `Assets.swf`).
#[must_use]
pub fn swc_contains_entry(path: &str, entry: &str) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return false;
    };
    zip.by_name(entry).is_ok()
}

/// Binary-asset payloads carried by one SWC's `library.swf`: class name →
/// verbatim `DefineBinaryData` payload, joined through the SWC's own
/// `SymbolClass` (mirrors the `SwcLibrary` asset flow at link fidelity:
/// the reference exports these same bytes for the linked scripts).
///
/// Only `SymbolClass`-bound `DefineBinaryData` ids are returned (the
/// shader `ByteArray` assets); `define_dedup` content keys prove the
/// payloads are shared verbatim. Errors (missing file, bad zip, bad SWF)
/// are `String`s: the caller skips asset staging, never fails the link.
///
/// `pub` for the CLI movie path, which derives the SWC locations from the
/// linked framework scripts (no new inputs needed).
pub fn swc_binary_asset_map(
    swc_path: &std::path::Path,
) -> Result<HashMap<String, Vec<u8>>, String> {
    let bytes = std::fs::read(swc_path).map_err(|e| format!("read {}: {e}", swc_path.display()))?;
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("zip: {e}"))?;
    let mut lib = zip
        .by_name("library.swf")
        .map_err(|e| format!("library.swf: {e}"))?;
    let mut swf_bytes = Vec::new();
    std::io::Read::read_to_end(&mut lib, &mut swf_bytes).map_err(|e| format!("read: {e}"))?;
    drop(lib);
    let buf = swf::decompress_swf(&swf_bytes[..]).map_err(|e| format!("decompress: {e}"))?;
    let movie = swf::parse_swf(&buf).map_err(|e| format!("parse: {e}"))?;
    let mut binaries: HashMap<u16, Vec<u8>> = HashMap::new();
    for tag in &movie.tags {
        if let swf::Tag::DefineBinaryData(data) = tag {
            binaries.insert(data.id, data.data.to_vec());
        }
    }
    let mut out: HashMap<String, Vec<u8>> = HashMap::new();
    for tag in &movie.tags {
        if let swf::Tag::SymbolClass(links) = tag {
            for link in links {
                if let Some(payload) = binaries.get(&link.id) {
                    out.insert(link.class_name.to_string_lossy(swf::UTF_8), payload.clone());
                }
            }
        }
    }
    Ok(out)
}

/// Temp ids of FXG-origin bindings (binding asset index selects a
/// [`PreparedAsset::Fxg`]), for the dedup exemption in [`dedup_defines`]
/// callers pass to [`finalize_asset_tags`].
#[must_use]
pub fn fxg_top_ids(bindings: &[(u16, Option<usize>)], prepared: &[PreparedAsset]) -> Vec<u16> {
    bindings
        .iter()
        .filter_map(|(id, index)| {
            let fxg = index
                .and_then(|i| prepared.get(i))
                .is_some_and(|asset| matches!(asset, PreparedAsset::Fxg { .. }));
            fxg.then_some(*id)
        })
        .collect()
}

/// Finalize temp asset tags: content-dedup walk ([`crate::define_dedup`]),
/// id rewrite, grid/license placement.
///
/// Returns `(defines, fonts)` in final-id order: non-font defines (with
/// `DefineScalingGrid` right after its sprite, like `visitAfter`) and
/// font tags (each `DefineFontName` license right after its font, sharing
/// its id). `bindings`/`exports` ids are rewritten in place.
///
/// `pub` for the CLI movie path (see [`PreparedAsset`]).
#[allow(
    clippy::type_complexity,
    reason = "paired (defines, fonts) return keeps the visitAfter emission order obvious at the single call site"
)]
pub fn finalize_asset_tags<'a>(
    temp_tags: &[swf::Tag<'a>],
    bindings: &mut [(u16, Option<usize>)],
    exports: &mut [(u16, String)],
    grids: Vec<(u16, swf::Rectangle<swf::Twips>)>,
    licenses: Vec<(u16, swf::Tag<'a>)>,
    exempt_tops: &[u16],
    frame: &str,
) -> Result<(Vec<swf::Tag<'a>>, Vec<swf::Tag<'a>>), LinkError> {
    let frame_err = |message: String| {
        LinkError::Asset(AssetError::Transcode {
            class_name: frame.to_string(),
            message,
        })
    };
    let tops: Vec<u16> = bindings.iter().map(|(id, _)| *id).collect();
    let (final_tags, temp2final) =
        crate::define_dedup::dedup_defines(temp_tags, &tops, exempt_tops).map_err(frame_err)?;
    for (id, _) in bindings.iter_mut() {
        *id = *temp2final
            .get(id)
            .ok_or_else(|| frame_err(format!("dropped binding {id}")))?;
    }
    for (id, _) in exports.iter_mut() {
        *id = *temp2final
            .get(id)
            .ok_or_else(|| frame_err(format!("dropped export {id}")))?;
    }
    // Licenses keyed by final font id (visitAfter order: right after font).
    let mut license_by_font: HashMap<u16, Vec<swf::Tag<'a>>> = HashMap::new();
    for (font_temp, license) in licenses {
        let font_final = *temp2final
            .get(&font_temp)
            .ok_or_else(|| frame_err(format!("dropped font {font_temp}")))?;
        let license = match license {
            swf::Tag::DefineFontName {
                name,
                copyright_info,
                ..
            } => swf::Tag::DefineFontName {
                id: font_final,
                name,
                copyright_info,
            },
            other => {
                return Err(frame_err(format!("expected font license, got {other:?}")));
            }
        };
        license_by_font.entry(font_final).or_default().push(license);
    }
    let mut grid_by_sprite: HashMap<u16, swf::Rectangle<swf::Twips>> = HashMap::new();
    for (sprite_temp, rect) in grids {
        if let Some(&sprite_final) = temp2final.get(&sprite_temp) {
            grid_by_sprite.entry(sprite_final).or_insert(rect);
        }
    }
    let mut defines = Vec::new();
    let mut fonts = Vec::new();
    for tag in final_tags {
        let is_font = matches!(
            tag,
            swf::Tag::DefineFont(_)
                | swf::Tag::DefineFont2(_)
                | swf::Tag::DefineFont4(_)
                | swf::Tag::DefineFontInfo(_)
                | swf::Tag::DefineFontAlignZones { .. }
                | swf::Tag::DefineFontName { .. }
        );
        let bucket = if is_font { &mut fonts } else { &mut defines };
        // Grid/license anchors: the final id of the just-pushed tag.
        let anchor = match &tag {
            swf::Tag::DefineShape(s) => Some(s.id),
            swf::Tag::DefineSprite(s) => Some(s.id),
            swf::Tag::DefineFont2(f) => Some(f.id),
            swf::Tag::DefineFont4(f) => Some(f.id),
            _ => None,
        };
        bucket.push(tag);
        if let Some(id) = anchor {
            if let Some(rect) = grid_by_sprite.remove(&id) {
                defines.push(swf::Tag::DefineScalingGrid {
                    id,
                    splitter_rect: rect,
                });
            }
            if let Some(licenses) = license_by_font.remove(&id) {
                fonts.extend(licenses);
            }
        }
    }
    Ok((defines, fonts))
}
