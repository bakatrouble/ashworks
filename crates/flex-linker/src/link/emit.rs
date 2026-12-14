//! `link::emit`: split from `link.rs` (asset tag emission + stub links).
use super::inner::link_inner;
use super::prepare::PreparedAsset;
use super::sprites::{emit_bitmap_sprite, emit_fxg_sprite, emit_svg_sprite};
use super::types::{
    AssetError, AssetKind, EmbedAsset, LinkConfig, LinkError, LinkUnit, PostLink,
    format_symbol_class_name,
};
use flex_media::{SymbolSource, extract_symbol_tags, make_sound, to_swf_font};
use std::collections::HashSet;

/// Stub link: units + config (+ optional SWC group/`EmbedAsset`s) →
/// SWF bytes. Single frame; `DoABC2` per non-internal unit in topo
/// order; `SymbolClass` binds root (id 0) plus one entry per asset.
pub fn link_with_assets<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    config: &LinkConfig,
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
    post_link: Option<&dyn PostLink>,
    assets: &[EmbedAsset],
) -> Result<Vec<u8>, LinkError> {
    link_inner(units, &[], config, swc, externs, post_link, assets)
}

/// Framework link: [`link_with_assets`] plus real `library.swf` ABCs
/// (reachable SWC scripts in dependency order, eager `DoABC2` per
/// script before compiled units; the synthetic version-stamp unit
/// never emits — it folds into `ProductInfo`/`Metadata`).
pub fn link_with_framework<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    framework: &[crate::FrameworkScript],
    config: &LinkConfig,
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
    post_link: Option<&dyn PostLink>,
    assets: &[EmbedAsset],
) -> Result<Vec<u8>, LinkError> {
    // A compiled unit redefining a linked framework def is a hard error in
    // Java (`MultipleDefinitionsException`); fail honestly here. Compare in
    // both QName folds (catalog ids are colon-form, units may be dot-form).
    let mut framework_defs: HashSet<String> = HashSet::new();
    for script in framework {
        for d in &script.defs {
            framework_defs.insert(d.clone());
            framework_defs.insert(d.replace(':', "."));
            framework_defs.insert(d.replace('.', ":"));
        }
    }
    for u in units {
        if crate::is_version_stamp(&u.name, &u.definitions) {
            continue;
        }
        for d in &u.definitions {
            if framework_defs.contains(d.as_str()) {
                return Err(LinkError::DuplicateSymbol(d.clone()));
            }
        }
    }
    link_inner(units, framework, config, swc, externs, post_link, assets)
}

/// Emit one asset's `Define*` tags in dependency order, recording
/// `SymbolClass` bindings and `ExportAssets` entries (insertion order).
/// Shared by the single-frame and FlexMovie paths. Ids are TEMPORARY;
/// the caller dedups and rewrites them (see [`crate::define_dedup`]).
/// `pub` for the CLI movie path (see [`PreparedAsset`]).
#[allow(
    clippy::too_many_arguments,
    reason = "positional tag-emission plumbing (slices plus out-params) mirrors the MovieEncoder visitAfter call shape"
)]
/// Mutable emission sinks shared by one asset's tag writers (tag
/// stream plus binding/export/grid/license side tables and next id).
struct EmitSinks<'x, 'a> {
    tags: &'x mut Vec<swf::Tag<'a>>,
    bindings: &'x mut Vec<(u16, Option<usize>)>,
    exports: &'x mut Vec<(u16, String)>,
    grids: &'x mut Vec<(u16, swf::Rectangle<swf::Twips>)>,
    licenses: &'x mut Vec<(u16, swf::Tag<'a>)>,
    /// Additional `SymbolClass` bindings beyond the one-per-asset main
    /// entries: `(temporary sprite id, qualified class name, asset
    /// index)` for FXG text wrappers (`addAdditionalSymbolClass`).
    extra_symbols: &'x mut Vec<(u16, String, usize)>,
    next_id: &'x mut u16,
}

/// Emit one `DefineFont2` plus the license that rides `visitAfter`
/// under the font's id.
fn emit_font2_tags<'a>(
    set: &'a flex_media::FontGlyphSet,
    version: u8,
    copyright: &'a str,
    name_index: usize,
    asset_index: usize,
    font_names: &'a [String],
    sinks: &mut EmitSinks<'_, 'a>,
) {
    let id = *sinks.next_id;
    *sinks.next_id += 1;
    let name = swf::SwfStr::from_utf8_str(&font_names[name_index]);
    // `to_swf_font` stamps a placeholder id; the allocated character id
    // owns the tag (bindings/licenses/dedup all key on it).
    let mut font = to_swf_font(set, name, version);
    font.id = id;
    sinks.tags.push(swf::Tag::DefineFont2(Box::new(font)));
    // The license rides `visitAfter`: no id of its own, emitted
    // right after its font under the font's (final) id. Java writes the
    // face's family name here, not the embed alias.
    sinks.licenses.push((
        id,
        swf::Tag::DefineFontName {
            id,
            name: swf::SwfStr::from_utf8_str(&set.family),
            copyright_info: swf::SwfStr::from_utf8_str(copyright),
        },
    ));
    sinks.bindings.push((id, Some(asset_index)));
}

/// Emit one `DefineFont4` (CFF passthrough; asset slices come from the
/// caller, so they outlive `write_swf` without any local owner).
fn emit_font4_tags<'a>(
    set_is_bold: bool,
    set_is_italic: bool,
    cff: &'a [u8],
    class_name: &'a str,
    asset_index: usize,
    sinks: &mut EmitSinks<'_, 'a>,
) {
    let id = *sinks.next_id;
    *sinks.next_id += 1;
    let name = swf::SwfStr::from_utf8_str(class_name);
    sinks.tags.push(swf::Tag::DefineFont4(swf::Font4 {
        id,
        is_italic: set_is_italic,
        is_bold: set_is_bold,
        name,
        data: Some(cff),
    }));
    sinks.bindings.push((id, Some(asset_index)));
}

/// Record one bitmap asset's bindings/exports plus its sprite grid when
/// the asset needed a smoothing/scale-9 sprite shell.
fn emit_bitmap_binding(
    wrapped: Option<(u16, Option<swf::Rectangle<swf::Twips>>)>,
    id: u16,
    asset_index: usize,
    export_name: &dyn Fn(Option<&str>) -> String,
    sinks: &mut EmitSinks<'_, '_>,
) {
    let top = wrapped.map_or(id, |(sprite, _)| sprite);
    if let Some((sprite, Some(rect))) = wrapped {
        sinks.grids.push((sprite, rect));
    }
    sinks.bindings.push((top, Some(asset_index)));
    sinks.exports.push((top, export_name(None)));
}

/// Emit one `SwfSymbol` asset's tags (contiguous id run per symbol).
fn emit_swf_symbol_tags<'a>(
    source: &'a SymbolSource,
    symbol: &str,
    scale9: Option<(f32, f32, f32, f32)>,
    asset_index: usize,
    asset_err: &dyn Fn(usize, String) -> LinkError,
    sinks: &mut EmitSinks<'_, 'a>,
) -> Result<(), LinkError> {
    let extracted = extract_symbol_tags(source, symbol, *sinks.next_id)
        .map_err(|m| asset_err(asset_index, m))?;
    let count = extracted.tags.len();
    let top = extracted.top_id;
    let name = extracted.export_name.clone();
    for tag in extracted.tags {
        sinks.tags.push(tag);
    }
    *sinks.next_id = sinks
        .next_id
        .checked_add(
            u16::try_from(count)
                .map_err(|_| asset_err(asset_index, "character id overflow".to_string()))?,
        )
        .ok_or_else(|| asset_err(asset_index, "character id overflow".to_string()))?;
    sinks.bindings.push((top, Some(asset_index)));
    sinks.exports.push((top, name));
    // `defineScalingGrid`: grid rides `visitAfter` the sprite.
    if let Some((top_y, left, bottom, right)) = scale9 {
        sinks.grids.push((
            top,
            swf::Rectangle {
                x_min: swf::Twips::from_pixels(f64::from(left)),
                x_max: swf::Twips::from_pixels(f64::from(right)),
                y_min: swf::Twips::from_pixels(f64::from(top_y)),
                y_max: swf::Twips::from_pixels(f64::from(bottom)),
            },
        ));
    }
    Ok(())
}

/// Asset Define* tag emission, one arm per [`PreparedAsset`] kind
/// (mirrors the `MovieTranscoder` per-kind branches).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "positional tag-emission plumbing over the AssetKind table mirrors the MovieEncoder visitAfter shape"
)]
pub fn emit_asset_tags<'a>(
    prepared: &'a [PreparedAsset],
    assets: &'a [EmbedAsset],
    font_names: &'a [String],
    tags: &mut Vec<swf::Tag<'a>>,
    bindings: &mut Vec<(u16, Option<usize>)>,
    exports: &mut Vec<(u16, String)>,
    grids: &mut Vec<(u16, swf::Rectangle<swf::Twips>)>,
    licenses: &mut Vec<(u16, swf::Tag<'a>)>,
    extra_symbols: &mut Vec<(u16, String, usize)>,
    next_id: &mut u16,
) -> Result<(), LinkError> {
    let asset_err = |asset_index: usize, message: String| {
        LinkError::Asset(AssetError::Transcode {
            class_name: assets[asset_index].class_name.clone(),
            message,
        })
    };
    for (asset_index, prep) in prepared.iter().enumerate() {
        // `ExportAssets` key: the generated class for every asset except
        // `SwfSymbol`, which exports under the source symbol
        // (`MovieTranscoder.extractDefineTag` keeps `tag.name`).
        let export_name = |extracted: Option<&str>| match extracted {
            Some(symbol) => symbol.to_string(),
            None => format_symbol_class_name(&assets[asset_index].class_name),
        };
        let mut sinks = EmitSinks {
            tags,
            bindings,
            exports,
            grids,
            licenses,
            extra_symbols,
            next_id,
        };
        let exports_before = sinks.exports.len();
        match prep {
            PreparedAsset::Font {
                set,
                version,
                copyright,
                name_index,
            } => {
                emit_font2_tags(
                    set,
                    *version,
                    copyright,
                    *name_index,
                    asset_index,
                    font_names,
                    &mut sinks,
                );
            }
            PreparedAsset::Font4 {
                set_is_bold,
                set_is_italic,
                cff,
            } => {
                emit_font4_tags(
                    *set_is_bold,
                    *set_is_italic,
                    cff,
                    &assets[asset_index].class_name,
                    asset_index,
                    &mut sinks,
                );
            }
            PreparedAsset::Jpeg { asset: jpeg } => {
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks.tags.push(swf::Tag::DefineBitsJpeg2 {
                    id,
                    jpeg_data: jpeg.data.as_slice(),
                });
                let wrapped = emit_bitmap_sprite(
                    sinks.tags,
                    sinks.next_id,
                    &assets[asset_index],
                    id,
                    jpeg.width,
                    jpeg.height,
                );
                emit_bitmap_binding(wrapped, id, asset_index, &export_name, &mut sinks);
            }
            PreparedAsset::Lossless {
                asset: lossless,
                zlib,
            } => {
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks
                    .tags
                    .push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                        version: 2,
                        id,
                        format: swf::BitmapFormat::Rgb32,
                        width: lossless.width,
                        height: lossless.height,
                        data: zlib.as_slice(),
                    }));
                let wrapped = emit_bitmap_sprite(
                    sinks.tags,
                    sinks.next_id,
                    &assets[asset_index],
                    id,
                    u32::from(lossless.width),
                    u32::from(lossless.height),
                );
                emit_bitmap_binding(wrapped, id, asset_index, &export_name, &mut sinks);
            }
            PreparedAsset::Jpeg3 { asset: jpeg3 } => {
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks
                    .tags
                    .push(swf::Tag::DefineBitsJpeg3(swf::DefineBitsJpeg3 {
                        id,
                        version: 3,
                        deblocking: swf::Fixed8::ZERO,
                        data: jpeg3.jpeg_data.as_slice(),
                        alpha_data: jpeg3.alpha_data.as_slice(),
                    }));
                sinks.bindings.push((id, Some(asset_index)));
                sinks.exports.push((id, export_name(None)));
            }
            PreparedAsset::Mp3 { info, data } => {
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks
                    .tags
                    .push(swf::Tag::DefineSound(make_sound(id, info, data)));
                sinks.bindings.push((id, Some(asset_index)));
                sinks.exports.push((id, export_name(None)));
            }
            PreparedAsset::Svg { build } => {
                let id = emit_svg_sprite(sinks.tags, sinks.next_id, build);
                sinks.bindings.push((id, Some(asset_index)));
                sinks.exports.push((id, export_name(None)));
            }
            PreparedAsset::Fxg { build } => {
                let (id, text_ids, group_ids) = emit_fxg_sprite(sinks.tags, sinks.next_id, build);
                sinks.bindings.push((id, Some(asset_index)));
                // Main graphic sprite is unnamed in the reference (no
                // export); text placeholders are named (`createDefineSprite`
                // className + random draw — simple name rides, masked).
                if let AssetKind::Fxg {
                    text_wrappers,
                    advanced_classes,
                    ..
                } = &assets[asset_index].kind
                {
                    for (name, text_id) in text_wrappers.iter().zip(text_ids.iter()) {
                        sinks
                            .extra_symbols
                            .push((*text_id, name.clone(), asset_index));
                        let simple = name.rsplit('.').next().unwrap_or(name.as_str());
                        sinks.exports.push((*text_id, simple.to_string()));
                    }
                    // Advanced-graphics classes bind to group sprites in
                    // document order (`FXGSymbolClass.addAdditionalSymbolClass`,
                    // FlexFXG2SWFTranscoder.java:368-452).
                    for (name, class) in advanced_classes.iter().zip(build.advanced_classes.iter())
                    {
                        if let Some(group_id) = group_ids.get(class.group_index) {
                            sinks
                                .extra_symbols
                                .push((*group_id, name.clone(), asset_index));
                        }
                    }
                }
            }
            PreparedAsset::SwfSymbol {
                source,
                symbol,
                scale9,
            } => {
                emit_swf_symbol_tags(source, symbol, *scale9, asset_index, &asset_err, &mut sinks)?;
            }
            PreparedAsset::WholeSwf => {
                // Whole-SWF branch: fresh empty `DefineSprite`
                // (identical sprites dedup at finalize).
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks.tags.push(swf::Tag::DefineSprite(swf::Sprite {
                    id,
                    num_frames: 0,
                    tags: Vec::new(),
                }));
                sinks.bindings.push((id, Some(asset_index)));
            }
            PreparedAsset::Binary => {
                let id = *sinks.next_id;
                *sinks.next_id += 1;
                sinks
                    .tags
                    .push(swf::Tag::DefineBinaryData(swf::DefineBinaryData {
                        id,
                        data: assets[asset_index].bytes.as_slice(),
                    }));
                sinks.bindings.push((id, Some(asset_index)));
                sinks.exports.push((id, export_name(None)));
            }
        }
        if !assets[asset_index].exported {
            sinks.exports.truncate(exports_before);
        }
    }
    Ok(())
}
