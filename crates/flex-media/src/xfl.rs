#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "XFL user units are small integers/halves; twips conversion rounds before casting, alpha clamped 0..1"
)]
//! XFL `DOMShape` lowering (slices A/I/K/M): fills+strokes
//! (`xfl_gradient`) and decoded `edges`-DSL edges (incl. `#`
//! morph quads) -> `DefineShape` records, near-flat quads
//! straightened. Cubics-only edges arrive pre-converted by
//! flex-xfl; a `cubics` edge beside `edges` is skipped.

use flex_xfl::{EdgeSegment, Matrix2d, ShapeInterior};
use std::collections::HashMap;

/// Java `Math.round` (half toward +inf): -60.5 -> -60, 107.5 -> 108.
fn twips(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

fn rounded(p: (f64, f64)) -> (i32, i32) {
    (twips(p.0), twips(p.1))
}

/// Flash straightens quads with control within 3.63 twips of
/// the chord line, unrounded (slice-K re-fit, 449 quads).
fn straightened(from: (f64, f64), ctrl: (f64, f64), end: (f64, f64)) -> bool {
    let vx = end.0 - from.0;
    let vy = end.1 - from.1;
    let chord = (vx * vx + vy * vy).sqrt();
    if chord == 0.0 {
        return ctrl == from;
    }
    let cross = (vx * (ctrl.1 - from.1) - vy * (ctrl.0 - from.0)).abs();
    cross / chord <= 3.63
}

pub(crate) fn parse_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

fn rel(from: (i32, i32), to: (i32, i32)) -> swf::PointDelta<swf::Twips> {
    swf::PointDelta {
        dx: swf::Twips::new(to.0 - from.0),
        dy: swf::Twips::new(to.1 - from.1),
    }
}

/// Shape-level matrix baked at publish: linear part dimensionless,
/// translation in px (x20 to twips), edge coords already twips.
struct Transform(Matrix2d);

impl Transform {
    fn apply(&self, p: (f64, f64)) -> (f64, f64) {
        let m = &self.0;
        (
            m.a * p.0 + m.c * p.1 + m.tx * 20.0,
            m.b * p.0 + m.d * p.1 + m.ty * 20.0,
        )
    }
}

struct StyleSets {
    fill_styles: Vec<swf::FillStyle>,
    line_styles: Vec<swf::LineStyle>,
    fill_map: HashMap<u16, u32>,
    line_map: HashMap<u16, u32>,
    max_width_twips: f64,
    has_alpha: bool,
}

fn build_styles(
    interior: &ShapeInterior,
    resolve_bitmap: &mut dyn FnMut(&str) -> Option<u16>,
) -> Option<StyleSets> {
    let mut fill_map: HashMap<u16, u32> = HashMap::new();
    let mut fill_styles = Vec::new();
    let mut has_alpha = false;
    for (pos, entry) in interior.fills.iter().enumerate() {
        let fill = crate::xfl_gradient::paint_fill_with_bitmap(&entry.fill, resolve_bitmap)?;
        has_alpha |= crate::xfl_gradient::fill_has_alpha(&fill);
        fill_styles.push(fill);
        fill_map.insert(entry.index, (pos + 1) as u32);
    }
    let mut line_map: HashMap<u16, u32> = HashMap::new();
    let mut line_styles = Vec::new();
    let mut max_width_twips = 0.0f64;
    for (pos, entry) in interior.strokes.iter().enumerate() {
        // Stroke `weight` is authored in points (px); edge coords are
        // already twips — the one mixed-unit pair in the schema.
        let width = (entry.weight.unwrap_or(1.0) * 20.0).round();
        max_width_twips = max_width_twips.max(width);
        let paint = crate::xfl_gradient::paint_fill_with_bitmap(&entry.paint, resolve_bitmap)?;
        has_alpha |= crate::xfl_gradient::fill_has_alpha(&paint);
        line_styles.push(
            swf::LineStyle::new()
                .with_width(swf::Twips::new(width as i32))
                .with_fill_style(paint),
        );
        line_map.insert(entry.index, (pos + 1) as u32);
    }
    Some(StyleSets {
        fill_styles,
        line_styles,
        fill_map,
        line_map,
        max_width_twips,
        has_alpha,
    })
}

/// Style index resolution: `Some(0)` = authored none (index 0),
/// `Some(n)` = SWF style slot, `None` = dangling reference.
fn resolve(map: &HashMap<u16, u32>, index: u16) -> Option<u32> {
    if index == 0 {
        Some(0)
    } else {
        map.get(&index).copied()
    }
}

type Bounds = (f64, f64, f64, f64);

fn grow(bounds: &mut Option<Bounds>, x: f64, y: f64) {
    *bounds = Some(match *bounds {
        None => (x, y, x, y),
        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
    });
}

fn curve_extremum(
    pen: (f64, f64),
    control: (f64, f64),
    end: (f64, f64),
    axis: usize,
) -> Option<(f64, f64)> {
    let (start, ctrl, stop) = match axis {
        0 => (pen.0, control.0, end.0),
        _ => (pen.1, control.1, end.1),
    };
    let denom = start - 2.0 * ctrl + stop;
    if denom == 0.0 {
        return None;
    }
    let t = (start - ctrl) / denom;
    if !(0.0..1.0).contains(&t) {
        return None;
    }
    let mt = 1.0 - t;
    Some((
        mt * mt * pen.0 + 2.0 * mt * t * control.0 + t * t * end.0,
        mt * mt * pen.1 + 2.0 * mt * t * control.1 + t * t * end.1,
    ))
}

/// Edge bounds over transformed anchors plus quadratic extrema.
fn edge_bounds(
    interior: &ShapeInterior,
    transform: &Transform,
    styles: &StyleSets,
) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for edge in &interior.edges {
        if edge.alternate {
            continue;
        }
        if !edge.decodable || edge.segments.is_empty() {
            return None;
        }
        if resolve(&styles.fill_map, edge.fill_style_0).is_none()
            || resolve(&styles.fill_map, edge.fill_style_1).is_none()
            || resolve(&styles.line_map, edge.stroke_style).is_none()
        {
            return None;
        }
        let mut pen = (0.0, 0.0);
        for segment in &edge.segments {
            match *segment {
                EdgeSegment::MoveTo(x, y) | EdgeSegment::LineTo(x, y) => {
                    let p = transform.apply((x, y));
                    grow(&mut bounds, p.0, p.1);
                    pen = p;
                }
                EdgeSegment::CurveTo(cx, cy, x, y) => {
                    let control = transform.apply((cx, cy));
                    let end = transform.apply((x, y));
                    grow(&mut bounds, end.0, end.1);
                    if !straightened(pen, control, end) {
                        for axis in 0..2 {
                            if let Some((ex, ey)) = curve_extremum(pen, control, end, axis) {
                                grow(&mut bounds, ex, ey);
                            }
                        }
                    }
                    pen = end;
                }
            }
        }
    }
    bounds
}

fn make_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> swf::Rectangle<swf::Twips> {
    swf::Rectangle {
        x_min: swf::Twips::new(twips(x0)),
        x_max: swf::Twips::new(twips(x1)),
        y_min: swf::Twips::new(twips(y0)),
        y_max: swf::Twips::new(twips(y1)),
    }
}

fn emit_records(
    interior: &ShapeInterior,
    transform: &Transform,
    styles: &StyleSets,
) -> Option<Vec<swf::ShapeRecord>> {
    use swf::ShapeRecord::{CurvedEdge, StraightEdge, StyleChange};
    let slot = |want: (u32, u32, u32), i: usize| match i {
        0 => want.0,
        1 => want.1,
        _ => want.2,
    };
    let mut records: Vec<swf::ShapeRecord> = Vec::new();
    let mut pen_pos: Option<(f64, f64)> = None;
    let mut current: Option<(u32, u32, u32)> = None;
    for edge in &interior.edges {
        if edge.alternate {
            continue;
        }
        let want = (
            resolve(&styles.fill_map, edge.fill_style_0)?,
            resolve(&styles.fill_map, edge.fill_style_1)?,
            resolve(&styles.line_map, edge.stroke_style)?,
        );
        let Some(EdgeSegment::MoveTo(raw_x, raw_y)) = edge.segments.first().copied() else {
            return None;
        };
        let start = transform.apply((raw_x, raw_y));
        let style_change = current != Some(want);
        if style_change || pen_pos != Some(start) {
            let changed = |i: usize| match current {
                None => slot(want, i) != 0,
                Some(c) => slot(c, i) != slot(want, i),
            };
            let emit = |i: usize| (style_change && changed(i)).then_some(slot(want, i));
            // Continuous edge runs switch styles move-less,
            // clearing slots with explicit 0 (paired skins).
            let continuous = pen_pos == Some(start);
            records.push(StyleChange(Box::new(swf::StyleChangeData {
                move_to: (!continuous).then_some(swf::Point {
                    x: swf::Twips::new(twips(start.0)),
                    y: swf::Twips::new(twips(start.1)),
                }),
                fill_style_0: emit(0),
                fill_style_1: emit(1),
                line_style: emit(2),
                new_styles: None,
            })));
            current = Some(want);
        }
        let mut from = start;
        for segment in &edge.segments[1..] {
            match *segment {
                EdgeSegment::LineTo(x, y) => {
                    let end = transform.apply((x, y));
                    records.push(StraightEdge {
                        delta: rel(rounded(from), rounded(end)),
                    });
                    from = end;
                }
                EdgeSegment::CurveTo(cx, cy, x, y) => {
                    let control = transform.apply((cx, cy));
                    let end = transform.apply((x, y));
                    let (from_r, ctrl_r, end_r) = (rounded(from), rounded(control), rounded(end));
                    if straightened(from, control, end) {
                        records.push(StraightEdge {
                            delta: rel(from_r, end_r),
                        });
                    } else {
                        records.push(CurvedEdge {
                            control_delta: rel(from_r, ctrl_r),
                            anchor_delta: rel(ctrl_r, end_r),
                        });
                    }
                    from = end;
                }
                EdgeSegment::MoveTo(x, y) => {
                    // Subpath restart mid-edge: StyleChange move
                    // with no style fields (styles carry over).
                    let start = transform.apply((x, y));
                    records.push(StyleChange(Box::new(swf::StyleChangeData {
                        move_to: Some(swf::Point {
                            x: swf::Twips::new(twips(start.0)),
                            y: swf::Twips::new(twips(start.1)),
                        }),
                        fill_style_0: None,
                        fill_style_1: None,
                        line_style: None,
                        new_styles: None,
                    })));
                    from = start;
                }
            }
        }
        pen_pos = Some(from);
    }
    Some(records)
}

/// Lower one `DOMShape` interior to a `DefineShape` (id 0; caller
/// assigns). `None` for unprovable interiors.
#[must_use]
pub fn lower_shape(interior: &ShapeInterior) -> Option<swf::Shape> {
    lower_shape_with(interior, true, &mut |_| None)
}

/// Like [`lower_shape`] with bitmap-fill resolution (the
/// `Lowerer` shape routes pass their bitmap-character
/// resolver; bitmap fills gate when it returns `None`).
/// `bake` false leaves the matrix unbaked (button records carry it).
#[must_use]
pub(crate) fn lower_shape_with(
    interior: &ShapeInterior,
    bake: bool,
    resolve_bitmap: &mut dyn FnMut(&str) -> Option<u16>,
) -> Option<swf::Shape> {
    let styles = build_styles(interior, resolve_bitmap)?;
    let matrix = if bake {
        interior.matrix.unwrap_or_default()
    } else {
        Matrix2d::default()
    };
    let transform = Transform(matrix);
    let (x_min, y_min, x_max, y_max) = edge_bounds(interior, &transform, &styles)?;
    let edge_rect = make_rect(x_min, y_min, x_max, y_max);
    // Shape bounds grow by half the widest stroke (Flash convention,
    // integer twips: a 1-twip hairline expands by 0).
    let half = (styles.max_width_twips / 2.0).floor();
    let shape_rect = make_rect(x_min - half, y_min - half, x_max + half, y_max + half);
    let records = emit_records(interior, &transform, &styles)?;
    let flags = if interior.strokes.iter().any(|entry| {
        entry
            .stroke_raw_attrs
            .get("scaleMode")
            .is_none_or(|mode| mode != "none")
            && entry
                .stroke_raw_attrs
                .get("solidStyle")
                .is_none_or(|style| style != "hairline")
    }) {
        swf::ShapeFlag::HAS_SCALING_STROKES
    } else {
        swf::ShapeFlag::empty()
    };
    let version = if !flags.is_empty() {
        4
    } else if styles.has_alpha {
        3
    } else {
        1
    };
    Some(swf::Shape {
        version,
        id: 0,
        shape_bounds: shape_rect,
        edge_bounds: edge_rect,
        flags,
        styles: swf::ShapeStyles {
            fill_styles: styles.fill_styles,
            line_styles: styles.line_styles,
        },
        shape: records,
    })
}

/// Canonical `DefineShape` payload bytes sans character id (header
/// and id stripped) for byte-equality comparison against exports.
/// `None` when the shape does not serialize (e.g. out-of-range
/// deltas for the tag version).
#[must_use]
pub fn shape_payload(shape: &swf::Shape) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    swf::write::write_tag(
        &swf::Tag::DefineShape(Box::new(shape.clone())),
        10,
        &mut buf,
    )
    .ok()?;
    let long = buf.get(1).is_some_and(|b| b & 0x3f == 0x3f);
    let start = if long { 8 } else { 2 };
    Some(buf[start + 2..].to_vec())
}
