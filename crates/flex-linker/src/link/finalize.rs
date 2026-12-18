//! `link::finalize`: split from `link.rs`.
use super::prepare::PreparedAsset;
use super::types::{AssetError, LinkError};
use flex_media::class_embed_css_name;
use std::collections::HashMap;

/// `SymbolClass` link order: input (asset) order. Entries bind by
/// class name / character id, so entry order is not behavioral
/// (root appended separately by the caller, like `MovieEncoder`
/// writes `topLevelClass` after the entries); this replaces the
/// reference `SymbolClass.class2tag` `HashMap` bucket walk.
#[must_use]
pub fn symbol_class_order(class_names: &[String]) -> Vec<usize> {
    (0..class_names.len()).collect()
}

/// Emit-stage walk: input order (see [`symbol_class_order`]).
/// Indices into `frame_walked_names` (already in
/// [`symbol_class_order`] order).
#[must_use]
pub fn symbol_class_emit_walk(frame_walked_names: &[String]) -> Vec<usize> {
    (0..frame_walked_names.len()).collect()
}

/// Full `SymbolClass` emission order from asset-order class names:
/// input order (see [`symbol_class_order`]).
#[must_use]
pub fn symbol_class_emit_order(class_names: &[String]) -> Vec<usize> {
    symbol_class_order(class_names)
}

/// Per-unit `Assets` order for CSS embeds (`_class_embed_css_*`
/// class names in generated-var order): input order. The caller
/// applies [`symbol_class_order`] afterwards; both are now input
/// order, replacing the reference `EmbedData.class2params` /
/// `Assets` `HashMap` walks (name binding makes the order
/// non-behavioral).
#[must_use]
pub fn css_embed_asset_order(class_names: &[String]) -> Vec<usize> {
    (0..class_names.len()).collect()
}

/// `SymbolClass`-bound class name for an `Assets.swf` cursor/symbol
/// export (mirrors the generated `_class_embed_css_*` names the
/// reference `SymbolClass` binds: `flex_media::class_embed_css_name`).
///
/// `resolved_source` is the `AtEmbed` resolved name for the
/// `Assets.swf` embed (`resolvedFile.getName()` with `'\'` -> `'/'`,
/// `AtEmbed.java:484-488`): for the stock SDK the `VirtualZipFile` name
/// `<framework.swc path>$Assets.swf` (`VirtualZipFile.java:187-188`).
/// The hash segment is `name_hash(resolved_source)`
/// (`flex_media::name_hash`, FNV-1a), never a pinned constant.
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
    let n_assets = bindings
        .iter()
        .filter_map(|(_, index)| *index)
        .max()
        .map_or(0, |max| max + 1);
    let frame_of_asset = vec![0; n_assets];
    let (mut frames, _) = finalize_asset_tags_partitioned(
        temp_tags,
        bindings,
        exports,
        grids,
        licenses,
        exempt_tops,
        &frame_of_asset,
        1,
        frame,
    )?;
    Ok(frames.pop().unwrap_or_default())
}

/// Character id of a finalized define tag (temp or final numbering).
fn finalized_tag_id(tag: &swf::Tag<'_>) -> Option<u16> {
    match tag {
        swf::Tag::DefineShape(s) => Some(s.id),
        swf::Tag::DefineSprite(s) => Some(s.id),
        swf::Tag::DefineBitsJpeg2 { id, .. } | swf::Tag::DefineFontName { id, .. } => Some(*id),
        swf::Tag::DefineBitsJpeg3(bits) => Some(bits.id),
        swf::Tag::DefineBitsLossless(b) => Some(b.id),
        swf::Tag::DefineBinaryData(d) => Some(d.id),
        swf::Tag::DefineSound(s) => Some(s.id),
        swf::Tag::DefineFont2(f) => Some(f.id),
        swf::Tag::DefineFont4(f) => Some(f.id),
        _ => None,
    }
}

/// Frame-partitioned finalize: `frame_of_asset[i]` is the frame slot
/// owning asset `i` (the reference exports each unit's assets on its
/// frame, `SimpleMovie.exportUnitOnFrame` reached per frame from
/// `FlexMovie.java:219-229`). Final ids stay global (the `done` set
/// spans the movie); each frame's bucket holds the defines first
/// defined while walking that frame's tops. Returns per-frame
/// `(defines, fonts)` plus the owning frame of every `ExportAssets`
/// entry (parallel to `exports` after id rewriting).
#[allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "mirrors finalize_asset_tags plus the frame partition inputs"
)]
pub fn finalize_asset_tags_partitioned<'a>(
    temp_tags: &[swf::Tag<'a>],
    bindings: &mut [(u16, Option<usize>)],
    exports: &mut [(u16, String)],
    grids: Vec<(u16, swf::Rectangle<swf::Twips>)>,
    licenses: Vec<(u16, swf::Tag<'a>)>,
    exempt_tops: &[u16],
    frame_of_asset: &[usize],
    num_frames: usize,
    frame: &str,
) -> Result<(Vec<(Vec<swf::Tag<'a>>, Vec<swf::Tag<'a>>)>, Vec<usize>), LinkError> {
    let frame_err = |message: String| {
        LinkError::Asset(AssetError::Transcode {
            class_name: frame.to_string(),
            message,
        })
    };
    let mut frame_tops: Vec<Vec<u16>> = vec![Vec::new(); num_frames.max(1)];
    for (id, index) in bindings.iter() {
        let slot = index
            .and_then(|i| frame_of_asset.get(i).copied())
            .unwrap_or(0)
            .min(num_frames.saturating_sub(1));
        frame_tops[slot].push(*id);
    }
    // Grid-aware keys: Java shape/sprite equality includes the
    // attached `DefineScalingGrid` (`DefineSprite.equals`,
    // `MovieEncoder` visitAfter), so payload-identical sprites
    // with different grids must not dedup-merge. First grid per
    // temp id wins (emit-side replacement already applied).
    let mut grid_keys: HashMap<u16, [i32; 4]> = HashMap::new();
    for (sprite_temp, rect) in &grids {
        grid_keys.entry(*sprite_temp).or_insert([
            rect.x_min.get(),
            rect.x_max.get(),
            rect.y_min.get(),
            rect.y_max.get(),
        ]);
    }
    let (final_frames, temp2final) = crate::define_dedup::dedup_defines_by_frame(
        temp_tags,
        &frame_tops,
        exempt_tops,
        &grid_keys,
    )
    .map_err(frame_err)?;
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
    // Owning frame per final id (for `ExportAssets` attribution).
    let mut frame_of_final: HashMap<u16, usize> = HashMap::new();
    for (slot, frame_tags) in final_frames.iter().enumerate() {
        for tag in frame_tags {
            if let Some(id) = finalized_tag_id(tag) {
                frame_of_final.insert(id, slot);
            }
        }
    }
    let export_frames: Vec<usize> = exports
        .iter()
        .map(|(id, _)| frame_of_final.get(id).copied().unwrap_or(0))
        .collect();
    Ok((
        bucket_final_frames(final_frames, &mut license_by_font, &mut grid_by_sprite),
        export_frames,
    ))
}

/// Split one frame's final-id tags into `(defines, fonts)` (visitAfter
/// order: `DefineScalingGrid` right after its sprite, font licenses
/// right after their font) and append per frame.
fn bucket_final_frames<'a>(
    final_frames: Vec<Vec<swf::Tag<'a>>>,
    license_by_font: &mut HashMap<u16, Vec<swf::Tag<'a>>>,
    grid_by_sprite: &mut HashMap<u16, swf::Rectangle<swf::Twips>>,
) -> Vec<(Vec<swf::Tag<'a>>, Vec<swf::Tag<'a>>)> {
    let mut out = Vec::with_capacity(final_frames.len());
    for final_tags in final_frames {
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
        out.push((defines, fonts));
    }
    out
}
