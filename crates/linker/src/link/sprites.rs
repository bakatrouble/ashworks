//! `link::sprites`: split from `link.rs`.
#![expect(
    clippy::cast_possible_truncation,
    reason = "SWF character ids are u16 by encoding; per-asset shape counts never approach the bound"
)]
use super::types::{AssetKind, EmbedAsset};
use flex_media::bitmap_fill_shape;

/// Wrap a bitmap in a sprite (`buildSmoothingSprite` /
/// `buildSlicedSprite`): top-level `DefineShape` (bitmap fill) + a
/// `DefineSprite` holding the `PlaceObject` (depth 10, identity matrix,
/// like Java).
///
/// Returns the sprite id plus the scale-9 splitter (when set), or `None`
/// for the bare-bits `buildBitmap` path (no sprite options set). The grid
/// is returned, not emitted: the dedup walk assigns final ids first and
/// the grid is emitted after its (final) sprite, like `visitAfter`.
pub(super) fn emit_bitmap_sprite(
    tags: &mut Vec<swf::Tag<'_>>,
    next_id: &mut u16,
    asset: &EmbedAsset,
    bits_id: u16,
    width: u32,
    height: u32,
) -> Option<(u16, Option<swf::Rectangle<swf::Twips>>)> {
    let (scale9, smoothing) = match &asset.kind {
        AssetKind::Jpeg { scale9, smoothing }
        | AssetKind::Png {
            scale9, smoothing, ..
        } => (scale9, *smoothing),
        _ => (&None, false),
    };
    if scale9.is_none() && !smoothing {
        return None;
    }
    let shape_id = *next_id;
    *next_id += 1;
    tags.push(swf::Tag::DefineShape(Box::new(bitmap_fill_shape(
        shape_id, bits_id, width, height, true, 2,
    ))));
    let sprite_id = *next_id;
    *next_id += 1;
    tags.push(swf::Tag::DefineSprite(swf::Sprite {
        id: sprite_id,
        num_frames: 1,
        tags: vec![swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 1,
            action: swf::PlaceObjectAction::Place(shape_id),
            depth: 10,
            matrix: Some(swf::Matrix::default()),
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        }))],
    }));
    let grid = scale9.as_ref().map(|(x, y, w, h)| {
        flex_media::Scale9Grid {
            x: *x,
            y: *y,
            width: *w,
            height: *h,
        }
        .to_splitter_rect(width, height)
    });
    Some((sprite_id, grid))
}

/// Patch bitmap-fill references in one shape (walk-order raster slots →
/// real character ids, like the linker emit pass remap).
fn patch_shape_raster_slots(shape: &mut swf::Shape, raster_ids: &[u16]) {
    for style in shape.styles.fill_styles.iter_mut().chain(
        shape
            .shape
            .iter_mut()
            .filter_map(|r| match r {
                swf::ShapeRecord::StyleChange(s) => s.new_styles.as_mut(),
                _ => None,
            })
            .flat_map(|s| s.fill_styles.iter_mut()),
    ) {
        if let swf::FillStyle::Bitmap { id, .. } = style {
            let slot = *id as usize;
            if slot < raster_ids.len() {
                *id = raster_ids[slot];
            }
        }
    }
}

/// Emit an SVG asset: `DefineBits*` per embedded raster, renumbered
/// top-level `DefineShape3` bodies, and the `DefineSprite(framecount = 1)`
/// shell holding only `PlaceObject`s (`SVGTranscoder` output, matching the
/// reference layout where shapes are frame-level defines). Returns the
/// sprite id.
pub(super) fn emit_svg_sprite<'a>(
    tags: &mut Vec<swf::Tag<'a>>,
    next_id: &mut u16,
    build: &'a flex_media::SvgSwfSprite,
) -> u16 {
    // Rasters first: shape bodies reference these ids.
    let mut raster_ids = Vec::with_capacity(build.rasters.len());
    for raster in &build.rasters {
        let id = *next_id;
        *next_id += 1;
        if raster.is_jpeg {
            tags.push(swf::Tag::DefineBitsJpeg2 {
                id,
                jpeg_data: raster.bytes.as_slice(),
            });
        } else {
            tags.push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                version: 2,
                id,
                format: swf::BitmapFormat::Rgb32,
                width: raster.width,
                height: raster.height,
                data: raster.data.as_slice(),
            }));
        }
        raster_ids.push(id);
    }
    // Renumber shapes/placements to fresh ids (the parse used base 0;
    // bitmap fills inside carry raster *slots*, patched below).
    let shape_base = *next_id;
    for (i, shape) in build.shapes.iter().enumerate() {
        let mut renumbered = shape.clone();
        renumbered.id = shape_base + i as u16;
        patch_shape_raster_slots(&mut renumbered, &raster_ids);
        tags.push(swf::Tag::DefineShape(Box::new(renumbered)));
    }
    let mut inner: Vec<swf::Tag<'_>> = Vec::new();
    for (i, place) in build.placements.iter().enumerate() {
        let color_transform = place.alpha.map(|a| swf::ColorTransform {
            a_multiply: swf::Fixed8::from_f32((a * 256.0).round() / 256.0),
            ..swf::ColorTransform::IDENTITY
        });
        inner.push(swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 2,
            action: swf::PlaceObjectAction::Place(shape_base + i as u16),
            depth: place.depth,
            matrix: Some(place.matrix),
            color_transform,
            ratio: None,
            name: None,
            clip_depth: place.clip_depth,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        })));
    }
    *next_id += build.shapes.len() as u16;
    let sprite_id = *next_id;
    *next_id += 1;
    // Batik's `SpriteTranscoder` tag list carries placements only; the
    // resulting `DefineSprite` framecount is 0 (unlike FXG's explicit 0
    // too — both transcoders leave the field unset).
    tags.push(swf::Tag::DefineSprite(swf::Sprite {
        id: sprite_id,
        num_frames: 0,
        tags: inner,
    }));
    sprite_id
}

/// FXG scale grid `(left, top, right, bottom)` in pixels to the SWF
/// splitter rect (Java `TypeHelper.rect`,
/// `FXG2SWFTranscoder.createDefineScalingGrid`, `:804-809`).
fn fxg_grid_rect(grid: flex_media::FxgScalingGrid) -> swf::Rectangle<swf::Twips> {
    swf::Rectangle {
        x_min: swf::Twips::from_pixels(f64::from(grid.0)),
        x_max: swf::Twips::from_pixels(f64::from(grid.2)),
        y_min: swf::Twips::from_pixels(f64::from(grid.1)),
        y_max: swf::Twips::from_pixels(f64::from(grid.3)),
    }
}

/// Emit an FXG asset in the reference transcoder order: each leaf shape
/// (`DefineShape4`) and each group sprite is defined as it finishes, and the
/// root `DefineSprite` (framecount 0, placements only) comes last. Returns
/// the root sprite id plus the character ids of the empty groups (the
/// per-`RichText`/`TextGraphic` placeholder sprites) in group-index
/// (document) order — the `SymbolClass` binding targets for the
/// generated wrapper classes (`FlexFXG2SWFTranscoder.flexText`).
pub(super) fn emit_fxg_sprite<'a>(
    tags: &mut Vec<swf::Tag<'a>>,
    next_id: &mut u16,
    build: &'a flex_media::FxgSwf,
    grids: &mut Vec<(u16, swf::Rectangle<swf::Twips>)>,
) -> (u16, Vec<u16>) {
    use flex_media::FxgPiece;
    let main = &build.main;
    let mut shape_ids = vec![0u16; main.shapes.len()];
    let mut group_ids = vec![0u16; main.groups.len()];
    let mut bitmap_ids = vec![0u16; main.bitmaps.len()];
    for piece in &main.order {
        let id = *next_id;
        *next_id += 1;
        match *piece {
            FxgPiece::Shape(index) => {
                if let Some(slot) = shape_ids.get_mut(index) {
                    *slot = id;
                }
                if let Some(shape) = main.shapes.get(index) {
                    let mut renumbered = shape.clone();
                    renumbered.id = id;
                    // Bitmap fills carry the bitmap's index; the bitmap is
                    // defined before any shape that fills with it.
                    patch_shape_raster_slots(&mut renumbered, &bitmap_ids);
                    tags.push(swf::Tag::DefineShape(Box::new(renumbered)));
                }
            }
            FxgPiece::Bitmap(index) => {
                if let Some(slot) = bitmap_ids.get_mut(index) {
                    *slot = id;
                }
                if let Some(bitmap) = main.bitmaps.get(index) {
                    tags.push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                        version: 2,
                        id,
                        format: swf::BitmapFormat::Rgb32,
                        width: bitmap.width,
                        height: bitmap.height,
                        data: bitmap.data.as_slice(),
                    }));
                }
            }
            FxgPiece::Group(index) => {
                if let Some(slot) = group_ids.get_mut(index) {
                    *slot = id;
                }
                if let Some(group) = main.groups.get(index) {
                    let inner = fxg_place_tags(&group.placements, &shape_ids, &group_ids);
                    tags.push(swf::Tag::DefineSprite(swf::Sprite {
                        id,
                        num_frames: 0,
                        tags: inner,
                    }));
                    // `DefineScalingGrid` rides right after its sprite
                    // (finalize inserts it from this sink).
                    if let Some(rect) = group.scaling_grid {
                        grids.push((id, fxg_grid_rect(rect)));
                    }
                }
            }
        }
    }
    let inner = fxg_place_tags(&main.placements, &shape_ids, &group_ids);
    let sprite_id = *next_id;
    *next_id += 1;
    tags.push(swf::Tag::DefineSprite(swf::Sprite {
        id: sprite_id,
        num_frames: 0,
        tags: inner,
    }));
    if let Some(rect) = main.scaling_grid {
        grids.push((sprite_id, fxg_grid_rect(rect)));
    }
    // Placeholder text sprites are the groups the transcoder leaves
    // empty (`emit_node` RichText branch); index order is document order.
    let text_ids: Vec<u16> = main
        .groups
        .iter()
        .enumerate()
        .filter(|(_, group)| group.placements.is_empty())
        .filter_map(|(index, _)| group_ids.get(index).copied())
        .filter(|id| *id != 0)
        .collect();
    (sprite_id, text_ids)
}

/// `PlaceObject` tags for one FXG display list, resolving each target to the
/// id its shape or group was defined under.
fn fxg_place_tags<'a>(
    placements: &[flex_media::FxgPlacement],
    shape_ids: &[u16],
    group_ids: &[u16],
) -> Vec<swf::Tag<'a>> {
    use flex_media::FxgTarget;
    placements
        .iter()
        .map(|place| {
            let character = match place.target {
                FxgTarget::Shape(index) => shape_ids.get(index).copied().unwrap_or(0),
                FxgTarget::Group(index) => group_ids.get(index).copied().unwrap_or(0),
            };
            let color_transform = place.color_transform.or_else(|| {
                place.alpha.map(|a| swf::ColorTransform {
                    a_multiply: swf::Fixed8::from_f32((a * 256.0).round() / 256.0),
                    ..swf::ColorTransform::IDENTITY
                })
            });
            swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
                version: 3,
                action: swf::PlaceObjectAction::Place(character),
                depth: place.depth,
                matrix: Some(place.matrix),
                color_transform,
                ratio: None,
                name: None,
                clip_depth: place.clip_depth,
                class_name: None,
                background_color: None,
                // Java `FXG2SWFTranscoder.placeObject` sets the PO3 blend
                // byte whenever the graphic context carries a blend mode
                // (`FXG2SWFTranscoder.java:650-661`); shape/group
                // placements resolve AUTO to NORMAL (default AUTO,
                // `GraphicContentNode.java:100`; AUTO->NORMAL for leaves
                // `FXG2SWFTranscoder.java:358-359`, for groups at alpha
                // 0/1 `:428-431`), while text placements carry none
                // (`FlexTextGraphicNode.java:119-136` fresh context).
                // Explicit non-AUTO modes and the Flex PixelBender
                // shader path stay unimplemented (documented residue;
                // the emit carries no blend attribute yet).
                blend_mode: place.blend_mode,
                filters: place.filters.clone(),
                clip_actions: None,
                has_image: false,
                is_bitmap_cached: None,
                is_visible: None,
                amf_data: None,
            }))
        })
        .collect()
}
