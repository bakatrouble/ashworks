// SPDX-License-Identifier: LGPL-3.0-or-later
//! Single-contour extraction and area check
//! (Java `MorphShapeTween.contour`, lines
//! 180-324; see `super::morph_shape_tween`
//! module doc for the flattening deviation).

use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

use super::morph_shape_tween::Curve;

fn near(a: i32, b: i32) -> bool {
    (i64::from(a) - i64::from(b)).abs() <= 2
}

/// Single-contour extraction (Java `contour`,
/// lines 180-324).
#[must_use]
pub(crate) fn contour(records: &[ShapeRecord], line_count: usize) -> Option<Vec<Curve>> {
    if line_count > 1 {
        return None;
    }
    let mut walk = ContourWalk {
        x: 0,
        y: 0,
        flags: 0,
        curves: Vec::new(),
    };
    for record in records {
        match record {
            ShapeRecord::StyleChange(style) => {
                if !walk.process_style(style) {
                    return None;
                }
            }
            ShapeRecord::Straight(edge) => walk.process_straight(edge),
            ShapeRecord::Curved(edge) => walk.process_curved(edge),
            ShapeRecord::End(_) => {}
        }
    }
    let all = &walk.curves;
    if (!walk.filled() && !walk.stroked()) || all.len() < 3 {
        return None;
    }
    let mut count = all.len();
    // Flash's compiled morphs often repeat the
    // outline for stroke and fill; collapse
    // only matching copies.
    if count.is_multiple_of(2) {
        let half = count / 2;
        let duplicate = (0..half).all(|i| {
            let a = &all[i];
            let b = &all[i + half];
            a.line == b.line
                && near(a.x, b.x)
                && near(a.y, b.y)
                && near(a.cx, b.cx)
                && near(a.cy, b.cy)
                && near(a.ex, b.ex)
                && near(a.ey, b.ey)
        });
        if duplicate {
            count = half;
        }
    }
    if !(3..=26).contains(&count) {
        return None;
    }
    let (mut whole_fill, mut whole_stroke) = (false, false);
    for offset in (0..all.len()).step_by(count) {
        let initial = all[offset];
        for v in 0..count {
            let curve = &all[offset + v];
            if curve.fill != initial.fill || curve.stroke != initial.stroke {
                return None;
            }
        }
        whole_fill |= initial.fill;
        whole_stroke |= initial.stroke;
    }
    if !whole_stroke && (!whole_fill || line_count == 1) {
        return None;
    }
    let mut result: Vec<Curve> = all[..count].to_vec();
    for i in 0..count {
        for j in 0..i {
            if result[i].x == result[j].x && result[i].y == result[j].y {
                return None; // Coincident vertices cannot carry hints.
            }
        }
    }
    let first = result[0];
    let last_index = count - 1;
    if !near(first.x, result[last_index].ex) || !near(first.y, result[last_index].ey) {
        return None;
    }
    result[last_index].ex = first.x;
    result[last_index].ey = first.y;
    for i in 1..count {
        if result[i].x != result[i - 1].ex || result[i].y != result[i - 1].ey {
            return None;
        }
    }
    if flattened_area(&result) <= 0.0 {
        return None;
    }
    Some(result)
}

/// Walk flag: a fill style was seen.
const CONTOUR_FILLED: u8 = 1;
/// Walk flag: a stroke style was seen.
const CONTOUR_STROKED: u8 = 1 << 1;
/// Walk flag: fill style 1 is active.
const CONTOUR_ACTIVE_FILL: u8 = 1 << 2;
/// Walk flag: stroke style 1 is active.
const CONTOUR_ACTIVE_STROKE: u8 = 1 << 3;

/// Mutable walk state of [`contour`].
struct ContourWalk {
    x: i32,
    y: i32,
    flags: u8,
    curves: Vec<Curve>,
}

impl ContourWalk {
    fn filled(&self) -> bool {
        self.flags & CONTOUR_FILLED != 0
    }

    fn stroked(&self) -> bool {
        self.flags & CONTOUR_STROKED != 0
    }

    fn process_style(&mut self, style: &StyleChangeRecord) -> bool {
        if style.state_new_styles
            || (style.state_fill_style1 && style.fill_style1 != 0)
            || (style.state_fill_style0 && style.fill_style0 != 0 && style.fill_style0 != 1)
        {
            return false;
        }
        if style.state_fill_style0 {
            if style.fill_style0 == 1 {
                self.flags |= CONTOUR_ACTIVE_FILL;
            } else {
                self.flags &= !CONTOUR_ACTIVE_FILL;
            }
        }
        if style.state_line_style {
            if style.line_style != 0 && style.line_style != 1 {
                return false;
            }
            if style.line_style == 1 {
                self.flags |= CONTOUR_ACTIVE_STROKE;
            } else {
                self.flags &= !CONTOUR_ACTIVE_STROKE;
            }
        }
        if style.state_fill_style0 && style.fill_style0 == 1 {
            self.flags |= CONTOUR_FILLED;
        }
        if style.state_line_style && style.line_style == 1 {
            self.flags |= CONTOUR_STROKED;
        }
        if style.state_move_to {
            self.x = style.move_delta_x;
            self.y = style.move_delta_y;
        }
        true
    }

    fn process_straight(&mut self, edge: &StraightEdgeRecord) {
        let curve = Curve {
            x: self.x,
            y: self.y,
            cx: self.x + edge.delta_x / 2,
            cy: self.y + edge.delta_y / 2,
            ex: self.x + edge.delta_x,
            ey: self.y + edge.delta_y,
            line: true,
            fill: self.flags & CONTOUR_ACTIVE_FILL != 0,
            stroke: self.flags & CONTOUR_ACTIVE_STROKE != 0,
        };
        self.x = curve.ex;
        self.y = curve.ey;
        self.curves.push(curve);
    }

    fn process_curved(&mut self, edge: &CurvedEdgeRecord) {
        let curve = Curve {
            x: self.x,
            y: self.y,
            cx: self.x + edge.control_delta_x,
            cy: self.y + edge.control_delta_y,
            ex: self.x + edge.control_delta_x + edge.anchor_delta_x,
            ey: self.y + edge.control_delta_y + edge.anchor_delta_y,
            line: false,
            fill: self.flags & CONTOUR_ACTIVE_FILL != 0,
            stroke: self.flags & CONTOUR_ACTIVE_STROKE != 0,
        };
        self.x = curve.ex;
        self.y = curve.ey;
        self.curves.push(curve);
    }
}

fn flattened_area(curves: &[Curve]) -> f64 {
    // Shoelace over flattened segments (Java
    // Path2D flattened at 0.5, LINETO sum).
    let mut points: Vec<(f64, f64)> = Vec::new();
    let first = &curves[0];
    points.push((f64::from(first.x), f64::from(first.y)));
    for curve in curves {
        if curve.line {
            points.push((f64::from(curve.ex), f64::from(curve.ey)));
        } else {
            flatten_quad(
                points.last().copied().unwrap_or((0.0, 0.0)),
                (f64::from(curve.cx), f64::from(curve.cy)),
                (f64::from(curve.ex), f64::from(curve.ey)),
                0.5,
                &mut points,
            );
        }
    }
    let mut area = 0.0;
    for window in points.windows(2) {
        area += window[0].0 * window[1].1 - window[1].0 * window[0].1;
    }
    area
}

fn flatten_quad(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    flatness: f64,
    out: &mut Vec<(f64, f64)>,
) {
    // Distance from control point to chord midpoint approx (Java flatness).
    let mx = p0.0.midpoint(p2.0).midpoint(p1.0);
    let my = p0.1.midpoint(p2.1).midpoint(p1.1);
    let cx = p0.0.midpoint(p2.0);
    let cy = p0.1.midpoint(p2.1);
    if (mx - cx).hypot(my - cy) <= flatness {
        out.push(p2);
        return;
    }
    let q0 = (p0.0.midpoint(p1.0), p0.1.midpoint(p1.1));
    let q1 = (p1.0.midpoint(p2.0), p1.1.midpoint(p2.1));
    let m = (q0.0.midpoint(q1.0), q0.1.midpoint(q1.1));
    flatten_quad(p0, q0, m, flatness, out);
    flatten_quad(m, q1, p2, flatness, out);
}
