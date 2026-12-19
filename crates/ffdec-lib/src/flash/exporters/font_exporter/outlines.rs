// SPDX-License-Identifier: LGPL-3.0-or-later
//! Glyph outline extraction for the font
//! exporter (split of `super` for the layout
//! gate): SWF shape-record walk, Java
//! coordinate transform, and the PUA code
//! remapping (`FontTag.java:901`).

use std::collections::HashSet;

use read_fonts::tables::glyf::CurvePoint;
use write_fonts::tables::glyf::Bbox;

use crate::flash::types::shape::Shape;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

/// One raw glyph contour point `(x, y, on_curve)`
/// in unscaled tag coordinates.
type RawPoint = (i32, i32, bool);

/// Outline of one glyph shape in raw tag
/// coordinates (Java `PathExporter` walk:
/// style-change moves finalize contours,
/// edges append endpoints; fills ignored).
/// Empty contours are dropped (Java
/// `finalizePath` keeps non-empty paths only).
pub(super) fn raw_contours(shape: &Shape) -> Vec<Vec<RawPoint>> {
    let mut contours: Vec<Vec<RawPoint>> = Vec::new();
    let mut current: Vec<RawPoint> = Vec::new();
    let mut pos: (i32, i32) = (0, 0);
    for record in &shape.shape_records {
        match record {
            ShapeRecord::StyleChange(style) => {
                if style.state_move_to {
                    if !current.is_empty() {
                        contours.push(std::mem::take(&mut current));
                    }
                    pos = (style.move_delta_x, style.move_delta_y);
                    current.push((pos.0, pos.1, true));
                }
            }
            ShapeRecord::Straight(edge) => {
                pos.0 += edge.delta_x;
                pos.1 += edge.delta_y;
                current.push((pos.0, pos.1, true));
            }
            ShapeRecord::Curved(edge) => {
                let control = (pos.0 + edge.control_delta_x, pos.1 + edge.control_delta_y);
                let anchor = (
                    control.0 + edge.anchor_delta_x,
                    control.1 + edge.anchor_delta_y,
                );
                current.push((control.0, control.1, false));
                current.push((anchor.0, anchor.1, true));
                pos = anchor;
            }
            ShapeRecord::End(_) => {}
        }
    }
    if !current.is_empty() {
        contours.push(current);
    }
    contours
}

/// Clamp to `i16` (font-unit ranges).
pub(super) fn clamp_i16(value: i32) -> i16 {
    i16::try_from(value.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(i16::MAX)
}

/// Clamp rounded font units to `u16` advances.
pub(super) fn clamp_u16(value: f64) -> u16 {
    let rounded = value.round().clamp(0.0, f64::from(u16::MAX));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value clamped to [0, 65535] above"
    )]
    let units = rounded as u16;
    units
}

/// Java `Math.round(v / divider)` clamped to
/// the `i16` font-unit range.
pub(super) fn java_round_div(value: i32, divider: f64) -> i16 {
    let rounded = (f64::from(value) / divider).round();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounded value clamped to i16 range below via clamp_i16 path"
    )]
    let as_i32 = rounded.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    clamp_i16(as_i32)
}

/// Transformed glyph point (Java
/// `transformX`/`transformY`):
/// `ceil(x/divider)`, `-ceil(y/divider)`.
pub(super) fn transform_point(point: RawPoint, divider: f64) -> CurvePoint {
    let x = (f64::from(point.0) / divider).ceil();
    let y = -(f64::from(point.1) / divider).ceil();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "coordinates clamped to i16 range"
    )]
    let (xi, yi) = (
        x.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i32,
        y.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i32,
    );
    CurvePoint {
        x: clamp_i16(xi),
        y: clamp_i16(yi),
        on_curve: point.2,
        cubic: false,
    }
}

/// Bounding box of transformed points.
pub(super) fn points_bbox(points: &[CurvePoint]) -> Option<Bbox> {
    let first = points.first()?;
    let mut bbox = Bbox {
        x_min: first.x,
        y_min: first.y,
        x_max: first.x,
        y_max: first.y,
    };
    for point in &points[1..] {
        bbox.x_min = bbox.x_min.min(point.x);
        bbox.y_min = bbox.y_min.min(point.y);
        bbox.x_max = bbox.x_max.max(point.x);
        bbox.y_max = bbox.y_max.max(point.y);
    }
    Some(bbox)
}

/// Mapped codepoints per glyph (Java
/// `getCharactersPuaMap`, FontTag.java:901):
/// first glyph keeps its code; duplicates and
/// surrogates take the next free Private Use
/// code from `U+E000`. Missing codes read as
/// `'?'` (Java v1 without companion).
pub(super) fn mapped_codes(codes: &[i32], glyph_count: usize) -> Vec<u32> {
    const PUA_MIN: u32 = 0xE000;
    const PUA_MAX: u32 = 0xF8FF;
    let raw: Vec<u32> = (0..glyph_count)
        .map(|i| {
            let code = codes.get(i).copied().unwrap_or(i32::from(b'?'));
            u32::try_from(code).unwrap_or(u32::from(b'?'))
        })
        .collect();
    let mut pua_used: HashSet<u32> = raw
        .iter()
        .copied()
        .filter(|c| (PUA_MIN..=PUA_MAX).contains(c))
        .collect();
    let mut processed: HashSet<u32> = HashSet::new();
    let mut next_pua = PUA_MIN;
    let mut mapped: Vec<u32> = Vec::with_capacity(raw.len());
    for code in raw {
        let is_surrogate = (0xD800..=0xDFFF).contains(&code);
        if is_surrogate || processed.contains(&code) {
            while pua_used.contains(&next_pua) && next_pua <= PUA_MAX {
                next_pua += 1;
            }
            mapped.push(next_pua);
            pua_used.insert(next_pua);
            next_pua += 1;
        } else {
            processed.insert(code);
            mapped.push(code);
        }
    }
    mapped
}
