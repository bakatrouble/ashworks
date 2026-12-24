// SPDX-License-Identifier: LGPL-3.0-or-later
//! Library-bitmap smoothing scan: the first
//! fill using a bitmap (document order) decides
//! the `DOMBitmapItem allowSmoothing` attribute
//! (`convertMedia`, `XFLConverter.java:2505-2555`).
//! Split from `media.rs` for the layout cap.

use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::fill_style::FillStyle;
use ffdec_swf::types::line_style_array::LineStyleArray;
use ffdec_swf::types::morph_fill_style::MorphFillStyle;
use ffdec_swf::types::morph_fill_style_array::MorphFillStyleArray;
use ffdec_swf::types::morph_line_style_array::MorphLineStyleArray;
use ffdec_swf::types::shape_with_style::ShapeWithStyle;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;

/// Smoothed flag for one bitmap fill type
/// (`Some(true)` smoothed, `Some(false)`
/// non-smoothed, `None` not a bitmap fill for
/// this bitmap).
fn fill_bitmap_mode(fill_style_type: i32, fill_bitmap_id: i32, bitmap_id: i32) -> Option<bool> {
    if fill_bitmap_id != bitmap_id {
        return None;
    }
    match fill_style_type {
        FillStyle::REPEATING_BITMAP | FillStyle::CLIPPED_BITMAP => Some(true),
        FillStyle::NON_SMOOTHED_REPEATING_BITMAP | FillStyle::NON_SMOOTHED_CLIPPED_BITMAP => {
            Some(false)
        }
        _ => None,
    }
}

/// Morph-fill twin of [`fill_bitmap_mode`]
/// (same type codes, distinct Java type).
fn morph_fill_bitmap_mode(
    fill_style_type: i32,
    fill_bitmap_id: i32,
    bitmap_id: i32,
) -> Option<bool> {
    if fill_bitmap_id != bitmap_id {
        return None;
    }
    match fill_style_type {
        MorphFillStyle::REPEATING_BITMAP | MorphFillStyle::CLIPPED_BITMAP => Some(true),
        MorphFillStyle::NON_SMOOTHED_REPEATING_BITMAP
        | MorphFillStyle::NON_SMOOTHED_CLIPPED_BITMAP => Some(false),
        _ => None,
    }
}

/// First bitmap fill for `bitmap_id` in one
/// shape's styled fills: initial fills, then
/// style-change new fills in record order,
/// then line-style fills (all emit
/// `BitmapFill` paints in XFL).
fn scan_shape_fills(shapes: &ShapeWithStyle, bitmap_id: i32) -> Option<bool> {
    for fill in &shapes.fill_styles.fill_styles {
        if let Some(mode) = fill_bitmap_mode(fill.fill_style_type, fill.bitmap_id, bitmap_id) {
            return Some(mode);
        }
    }
    for record in &shapes.shape_records {
        if let ShapeRecord::StyleChange(scr) = record
            && scr.state_new_styles
            && let Some(new_fills) = &scr.fill_styles
        {
            for fill in &new_fills.fill_styles {
                if let Some(mode) =
                    fill_bitmap_mode(fill.fill_style_type, fill.bitmap_id, bitmap_id)
                {
                    return Some(mode);
                }
            }
        }
    }
    if let LineStyleArray::V2(lines) = &shapes.line_styles {
        for line in lines {
            if line.has_fill_flag
                && let Some(fill) = &line.fill_type
                && let Some(mode) =
                    fill_bitmap_mode(fill.fill_style_type, fill.bitmap_id, bitmap_id)
            {
                return Some(mode);
            }
        }
    }
    None
}

/// First bitmap fill for `bitmap_id` in one
/// morph shape's styled fills (morph fills
/// carry one type for both ends).
fn scan_morph_fills(
    fills: &MorphFillStyleArray,
    lines: &MorphLineStyleArray,
    bitmap_id: i32,
) -> Option<bool> {
    for fill in &fills.fill_styles {
        if let Some(mode) = morph_fill_bitmap_mode(fill.fill_style_type, fill.bitmap_id, bitmap_id)
        {
            return Some(mode);
        }
    }
    if let MorphLineStyleArray::V2(line_styles) = lines {
        for line in line_styles {
            if line.has_fill_flag
                && let Some(fill) = &line.fill_type
                && let Some(mode) =
                    morph_fill_bitmap_mode(fill.fill_style_type, fill.bitmap_id, bitmap_id)
            {
                return Some(mode);
            }
        }
    }
    None
}

/// Document-order walk: sprite sub-tags nest
/// at the sprite tag's position.
fn scan_tags_for_bitmap(tags: &[ResolvedTag], bitmap_id: i32) -> Option<bool> {
    for tag in tags {
        let found = match tag {
            ResolvedTag::DefineShape(t) => scan_shape_fills(&t.shapes, bitmap_id),
            ResolvedTag::DefineShape2(t) => scan_shape_fills(&t.shapes, bitmap_id),
            ResolvedTag::DefineShape3(t) => scan_shape_fills(&t.shapes, bitmap_id),
            ResolvedTag::DefineShape4(t) => scan_shape_fills(&t.shapes, bitmap_id),
            ResolvedTag::DefineMorphShape(t) => {
                scan_morph_fills(&t.morph_fill_styles, &t.morph_line_styles, bitmap_id)
            }
            ResolvedTag::DefineMorphShape2(t) => {
                scan_morph_fills(&t.morph_fill_styles, &t.morph_line_styles, bitmap_id)
            }
            ResolvedTag::DefineSprite(t) => scan_tags_for_bitmap(&t.sub_tags, bitmap_id),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Whether the first fill using this bitmap
/// (document order) is smoothed (Java
/// `convertMedia` allowSmoothing scan,
/// `XFLConverter.java:2505-2535`; the port's
/// walk additionally covers sprite-nested,
/// morph and line-style fills — see the
/// `media` module deviations). XFL carries
/// smoothing only on the library bitmap item,
/// so a bitmap used in both modes keeps the
/// first fill's mode, as upstream.
#[must_use]
pub fn bitmap_allow_smoothing(swf: &Swf, bitmap_id: i32) -> bool {
    scan_tags_for_bitmap(&swf.tags, bitmap_id).unwrap_or(false)
}
