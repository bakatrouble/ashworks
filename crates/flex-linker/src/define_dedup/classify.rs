//! `define_dedup::classify`: split from `define_dedup.rs`.
#![allow(
    clippy::cast_possible_truncation,
    reason = "canonical keys mirror SWF enum field widths (u8), which are bounded by the encoding"
)]
/// Reference-key lookup for bitmap-fill children: temp id to canonical key.
type ChildKeyFn<'a> = &'a dyn Fn(u16) -> Result<CanonKey, String>;

use super::keys::{
    CanonKey, FillKey, FontGlyphKey, JoinKey, LineKey, PlaceKey, PlaceTargetKey, RecKey,
    bitmap_format_key, color_transform_key, gradient_key, matrix_key, rect_key,
};
use std::collections::HashMap;

fn fill_key(fill: &swf::FillStyle, child: ChildKeyFn<'_>) -> Result<FillKey, String> {
    match fill {
        swf::FillStyle::Color(c) => Ok(FillKey::Color {
            rgba: [c.r, c.g, c.b, c.a],
        }),
        swf::FillStyle::LinearGradient(g) => Ok(FillKey::LinearGradient {
            gradient: gradient_key(g),
        }),
        swf::FillStyle::RadialGradient(g) => Ok(FillKey::RadialGradient {
            gradient: gradient_key(g),
        }),
        swf::FillStyle::FocalGradient {
            gradient,
            focal_point,
        } => Ok(FillKey::FocalGradient {
            gradient: gradient_key(gradient),
            focal: focal_point.get(),
        }),
        swf::FillStyle::Bitmap {
            id,
            matrix,
            is_smoothed,
            is_repeating,
        } => Ok(FillKey::Bitmap {
            target: Box::new(child(*id)?),
            matrix: matrix_key(matrix),
            smoothed: *is_smoothed,
            repeating: *is_repeating,
        }),
    }
}

fn line_key(line: &swf::LineStyle, child: ChildKeyFn<'_>) -> Result<LineKey, String> {
    // `LineStyle` has no public flags accessor; the SWF-relevant bits are
    // the pixel-hinting / no-close / no-scale triple Ruffle round-trips.
    let mut flags = 0u16;
    if line.is_pixel_hinted() {
        flags |= 1;
    }
    if !line.allow_close() {
        flags |= 1 << 1;
    }
    if !line.allow_scale_x() {
        flags |= 1 << 2;
    }
    if !line.allow_scale_y() {
        flags |= 1 << 3;
    }
    let join = match line.join_style() {
        swf::LineJoinStyle::Round => JoinKey::Round,
        swf::LineJoinStyle::Bevel => JoinKey::Bevel,
        swf::LineJoinStyle::Miter(m) => JoinKey::Miter(m.get()),
    };
    Ok(LineKey {
        width: line.width().get(),
        fill: fill_key(line.fill_style(), child)?,
        flags,
        join,
    })
}

fn rec_key(rec: &swf::ShapeRecord, child: ChildKeyFn<'_>) -> Result<RecKey, String> {
    match rec {
        swf::ShapeRecord::StyleChange(s) => Ok(RecKey::StyleChange {
            move_to: s.move_to.as_ref().map(|p| (p.x.get(), p.y.get())),
            fill_0: s.fill_style_0,
            fill_1: s.fill_style_1,
            line: s.line_style,
            new_styles: s
                .new_styles
                .as_ref()
                .map(|styles| {
                    styles
                        .fill_styles
                        .iter()
                        .map(|f| fill_key(f, child))
                        .collect::<Result<Vec<_>, _>>()
                        .and_then(|fills| {
                            styles
                                .line_styles
                                .iter()
                                .map(|l| line_key(l, child))
                                .collect::<Result<Vec<_>, _>>()
                                .map(|lines| (fills, lines))
                        })
                })
                .transpose()?,
        }),
        swf::ShapeRecord::StraightEdge { delta } => Ok(RecKey::StraightEdge {
            dx: delta.dx.get(),
            dy: delta.dy.get(),
        }),
        swf::ShapeRecord::CurvedEdge {
            control_delta,
            anchor_delta,
        } => Ok(RecKey::CurvedEdge {
            cdx: control_delta.dx.get(),
            cdy: control_delta.dy.get(),
            adx: anchor_delta.dx.get(),
            ady: anchor_delta.dy.get(),
        }),
    }
}

/// Build the canonical key for the tag with temp id `id`.
///
/// `memo` must already hold keys for every transitively referenced tag
/// (the driver keys children first, post-order like Java `define`); a miss
/// is an internal error, never silently fabricated.
/// Canonical key for one `DefineShape` (bounds + records + edge bounds +
/// flags, mirroring the Java `equals` field list).
fn shape_key(
    shape: &swf::Shape,
    child: ChildKeyFn<'_>,
    grid: Option<(u16, [i32; 4])>,
) -> Result<CanonKey, String> {
    Ok(CanonKey::Shape {
        version: shape.version,
        bounds: rect_key(&shape.shape_bounds),
        edge: rect_key(&shape.edge_bounds),
        flags: shape.flags.bits(),
        grid,
        styles: (
            shape
                .styles
                .fill_styles
                .iter()
                .map(|f| fill_key(f, child))
                .collect::<Result<Vec<_>, _>>()?,
            shape
                .styles
                .line_styles
                .iter()
                .map(|l| line_key(l, child))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        records: shape
            .shape
            .iter()
            .map(|r| rec_key(r, child))
            .collect::<Result<Vec<_>, _>>()?,
    })
}

/// Canonical key for one `DefineSprite` (frame count + `PlaceObject` list;
/// structural `ShowFrame`/`End` tags are implied by the frame count).
fn sprite_key(
    sprite: &swf::Sprite,
    child: ChildKeyFn<'_>,
    grid: Option<(u16, [i32; 4])>,
) -> Result<CanonKey, String> {
    Ok(CanonKey::Sprite {
        frames: sprite.num_frames,
        grid,
        places: sprite
            .tags
            .iter()
            .filter_map(|t| match t {
                swf::Tag::ShowFrame | swf::Tag::End => Option::None,
                swf::Tag::PlaceObject(place) => Some(place_key(place, &child)),
                _ => {
                    // Marker handled below via the collect error path.
                    Some(Err("non-place tag inside symbol sprite".to_string()))
                }
            })
            .collect::<Result<Vec<_>, _>>()?,
    })
}

fn place_key(place: &swf::PlaceObject<'_>, child: &ChildKeyFn<'_>) -> Result<PlaceKey, String> {
    // Java explicitly skips filters in equals; the key does too
    // (emission keeps them).
    if place.clip_actions.is_some() {
        // Clip actions are not keyed; honest gap.
        return Err("clip actions in symbol closures are not keyed".to_string());
    }
    let target = match place.action {
        swf::PlaceObjectAction::Place(cid) => PlaceTargetKey::Place(Box::new(child(cid)?)),
        swf::PlaceObjectAction::Replace(cid) => PlaceTargetKey::Replace(Box::new(child(cid)?)),
        swf::PlaceObjectAction::Modify => PlaceTargetKey::Modify,
        swf::PlaceObjectAction::None => PlaceTargetKey::None,
    };
    Ok(PlaceKey {
        version: place.version,
        target,
        depth: place.depth,
        matrix: place.matrix.as_ref().map(matrix_key),
        color_transform: place.color_transform.as_ref().map(color_transform_key),
        ratio: place.ratio,
        name: place.name.as_ref().map(|s| s.as_bytes().to_vec()),
        clip_depth: place.clip_depth,
        class_name: place.class_name.as_ref().map(|s| s.as_bytes().to_vec()),
        blend_mode: place.blend_mode.map(|b| b as u8),
    })
}

/// Canonical key for one `DefineFont2` (tables + optional layout).
fn font2_key(font: &swf::Font, child: ChildKeyFn<'_>) -> Result<CanonKey, String> {
    Ok(CanonKey::Font2 {
        version: font.version,
        name: font.name.as_bytes().to_vec(),
        flags: font.flags.bits(),
        glyphs: font
            .glyphs
            .iter()
            .map(|g| {
                g.shape_records
                    .iter()
                    .map(|r| rec_key(r, child))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|records| FontGlyphKey {
                        records,
                        code: g.code,
                        advance: g.advance,
                        bounds: g.bounds.as_ref().map_or([0, 0, 0, 0], rect_key),
                    })
            })
            .collect::<Result<Vec<_>, _>>()?,
        layout: font.layout.as_ref().map(|l| {
            (
                l.ascent,
                l.descent,
                l.leading,
                l.kerning
                    .iter()
                    .map(|k| (k.left_code, k.right_code, k.adjustment.get()))
                    .collect(),
            )
        }),
    })
}

pub(super) fn key_of<S: std::hash::BuildHasher>(
    id: u16,
    lookup: &HashMap<u16, &swf::Tag<'_>>,
    memo: &HashMap<u16, CanonKey>,
    grids: &HashMap<u16, [i32; 4], S>,
) -> Result<CanonKey, String> {
    let tag = lookup
        .get(&id)
        .ok_or_else(|| format!("dedup walk references unknown tag {id}"))?;
    let child = |cid: u16| {
        memo.get(&cid)
            .cloned()
            .ok_or_else(|| format!("unkeyed child tag {cid} of {id}"))
    };
    // Java `DefineScalingGrid.equals` compares `scalingTarget` by
    // identity (`DefineScalingGrid.java`, `equals`): two distinct
    // grid-bearing instances never compare equal, so the rect keys
    // beside the temp id (instance identity) here.
    let grid = grids.get(&id).map(|rect| (id, *rect));
    match tag {
        swf::Tag::DefineShape(shape) => shape_key(shape, &child, grid),
        swf::Tag::DefineSprite(sprite) => sprite_key(sprite, &child, grid),
        swf::Tag::DefineBitsJpeg2 { jpeg_data, .. } => Ok(CanonKey::BitsJpeg {
            data: jpeg_data.to_vec(),
        }),
        swf::Tag::DefineBitsJpeg3(bits) => Ok(CanonKey::BitsJpeg3 {
            version: bits.version,
            deblocking: bits.deblocking.get(),
            data: bits.data.to_vec(),
            alpha_data: bits.alpha_data.to_vec(),
        }),
        swf::Tag::DefineBitsLossless(bits) => Ok(CanonKey::BitsLossless {
            version: bits.version,
            format: bitmap_format_key(bits.format),
            width: bits.width,
            height: bits.height,
            data: bits.data.to_vec(),
        }),
        swf::Tag::DefineBinaryData(data) => Ok(CanonKey::Binary {
            data: data.data.to_vec(),
        }),
        swf::Tag::DefineSound(sound) => Ok(CanonKey::Sound {
            id: sound.id,
            compression: sound.format.compression as u8,
            rate: sound.format.sample_rate,
            stereo: sound.format.is_stereo,
            bits_16: sound.format.is_16_bit,
            samples: sound.num_samples,
            data: sound.data.to_vec(),
        }),
        swf::Tag::DefineFont2(font) => font2_key(font, &child),
        swf::Tag::DefineFont4(font) => Ok(CanonKey::Font4 {
            italic: font.is_italic,
            bold: font.is_bold,
            name: font.name.as_bytes().to_vec(),
            data: font.data.map_or_default(<[u8]>::to_vec),
        }),
        swf::Tag::DefineFontName {
            name,
            copyright_info,
            ..
        } => Ok(CanonKey::FontName {
            name: name.as_bytes().to_vec(),
            copyright: copyright_info.as_bytes().to_vec(),
        }),
        other => {
            let name = format!("{other:?}");
            let name = name.split(['(', '{']).next().unwrap_or("?").trim();
            Err(format!("dedup walk hit unexpected tag {name}"))
        }
    }
}
