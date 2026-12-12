#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Java ShapeHelper.addJoint2Bounds port: rint/int casts contractual; coordinates canvas-bounded"
)]
use super::bounds::{move_point, rint};
use super::gradient::TwipBounds;

fn is_style_change(rec: &swf::ShapeRecord) -> bool {
    matches!(rec, swf::ShapeRecord::StyleChange(_))
}

/// Absolute anchor point after each record (`ShapeHelper.getCoordinates`).
fn coordinates(records: &[swf::ShapeRecord]) -> Vec<(i32, i32)> {
    let mut out = Vec::with_capacity(records.len());
    let mut prev = (0, 0);
    for rec in records {
        prev = match rec {
            swf::ShapeRecord::StyleChange(_) => move_point(rec).unwrap_or(prev),
            swf::ShapeRecord::StraightEdge { delta } => {
                (prev.0 + delta.dx.get(), prev.1 + delta.dy.get())
            }
            swf::ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => (
                prev.0 + control_delta.dx.get() + anchor_delta.dx.get(),
                prev.1 + control_delta.dy.get() + anchor_delta.dy.get(),
            ),
        };
        out.push(prev);
    }
    out
}

/// Java `getQTangent`: start tangent, falling back to the full chord
/// when the control coincides with the anchor.
fn q_tangent(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), start: bool) -> (f64, f64) {
    if start {
        if p0 == p1 {
            (p2.0 - p0.0, p2.1 - p0.1)
        } else {
            (p1.0 - p0.0, p1.1 - p0.1)
        }
    } else if p2 == p1 {
        (p2.0 - p0.0, p2.1 - p0.1)
    } else {
        (p2.0 - p1.0, p2.1 - p1.1)
    }
}

fn tangent(rec: &swf::ShapeRecord, start: bool, x: i32, y: i32) -> (f64, f64) {
    let p0 = (f64::from(x), f64::from(y));
    match rec {
        swf::ShapeRecord::StraightEdge { delta } => {
            (f64::from(delta.dx.get()), f64::from(delta.dy.get()))
        }
        swf::ShapeRecord::CurvedEdge {
            control_delta,
            anchor_delta,
        } => {
            let p1 = (
                p0.0 + f64::from(control_delta.dx.get()),
                p0.1 + f64::from(control_delta.dy.get()),
            );
            let p2 = (
                p1.0 + f64::from(anchor_delta.dx.get()),
                p1.1 + f64::from(anchor_delta.dy.get()),
            );
            q_tangent(p0, p1, p2, start)
        }
        swf::ShapeRecord::StyleChange(_) => (0.0, 0.0),
    }
}

fn tangent_valid(rec: &swf::ShapeRecord, x: i32, y: i32) -> bool {
    let t = tangent(rec, true, x, y);
    t.0 != 0.0 || t.1 != 0.0
}

/// Java `getPointLength` (note the signed-y quirk when x is 0).
fn point_length(p: (f64, f64)) -> f64 {
    if p.0 == 0.0 {
        p.1
    } else {
        (p.0 * p.0 + p.1 * p.1).sqrt()
    }
}

fn normalize(p: (f64, f64), len: f64) -> (f64, f64) {
    let l = point_length(p);
    let s = len / l;
    (p.0 * s, p.1 * s)
}

fn rect_union_point(rect: TwipBounds, px: i32, py: i32) -> TwipBounds {
    (
        rect.0.min(px),
        rect.1.max(px),
        rect.2.min(py),
        rect.3.max(py),
    )
}

/// Java `ShapeHelper.addMiterLimitStrokeToBounds`.
#[allow(
    clippy::too_many_arguments,
    reason = "direct port of the Java signature (segment1, segment2, limit, halfWeight, bbox, prev, joint)"
)]
fn add_miter_limit_to_bounds(
    seg1: &swf::ShapeRecord,
    seg2: &swf::ShapeRecord,
    miter_limit: f64,
    half_weight: f64,
    rect: TwipBounds,
    prev: (i32, i32),
    joint: (i32, i32),
) -> TwipBounds {
    let inner = f64::from(joint.0 - rect.0) > miter_limit * half_weight
        && f64::from(rect.1 - joint.0) > miter_limit * half_weight
        && f64::from(joint.1 - rect.2) > miter_limit * half_weight
        && f64::from(rect.3 - joint.1) > miter_limit * half_weight;
    if inner {
        return rect;
    }
    let mut t0 = tangent(seg1, false, prev.0, prev.1);
    let t1_raw = tangent(seg2, true, joint.0, joint.1);
    if point_length(t0) == 0.0 || point_length(t1_raw) == 0.0 {
        return rect;
    }
    t0 = normalize(t0, 1.0);
    t0 = (-t0.0, -t0.1);
    let t1 = normalize(t1_raw, 1.0);
    let half = ((t1.0 - t0.0) * 0.5, (t1.1 - t0.1) * 0.5);
    let sin_half = point_length(half);
    if sin_half.abs() < 1.0e-9 {
        return rect;
    }
    let bisect = (-0.5 * (t0.0 + t1.0), -0.5 * (t0.1 + t1.1));
    let bisect_len = point_length(bisect);
    if bisect_len == 0.0 {
        return rect;
    }
    let (jx, jy) = (f64::from(joint.0), f64::from(joint.1));
    if sin_half == 0.0 || miter_limit < 1.0 / sin_half {
        let b = normalize(bisect, 1.0);
        let h = normalize(
            half,
            (half_weight - miter_limit * half_weight * sin_half) / bisect_len,
        );
        let base = (
            jx + miter_limit * half_weight * b.0,
            jy + miter_limit * half_weight * b.1,
        );
        let rect = rect_union_point(rect, rint(base.0 + h.0), rint(base.1 + h.1));
        rect_union_point(rect, rint(base.0 - h.0), rint(base.1 - h.1))
    } else {
        let b = normalize(bisect, 1.0);
        let tip = (
            jx + b.0 * half_weight / sin_half,
            jy + b.1 * half_weight / sin_half,
        );
        rect_union_point(rect, rint(tip.0), rint(tip.1))
    }
}

/// Java `ShapeHelper.addJoint2Bounds` walk.
pub(crate) fn add_joint2_bounds(
    records: &[swf::ShapeRecord],
    miter_limit_raw: f64,
    half_weight: f64,
    rect: TwipBounds,
) -> TwipBounds {
    let miter_limit = if miter_limit_raw < 1.0 {
        1.0
    } else {
        miter_limit_raw
    };
    let coords = coordinates(records);
    let count = records.len();
    let mut rect = rect;
    let (mut start, mut last_open) = (0usize, 0usize);
    let (mut last_move_x, mut last_move_y) = (0, 0);
    let (mut x, mut y) = (0, 0);
    loop {
        while start < count && !is_style_change(&records[start]) {
            if start == 0 {
                break;
            }
            x = coords[start - 1].0;
            y = coords[start - 1].1;
            if tangent_valid(&records[start], x, y) {
                break;
            }
            start += 1;
        }
        if start >= count {
            break;
        }
        if is_style_change(&records[start]) {
            last_open = start + 1;
            if let Some((mx, my)) = move_point(&records[start]) {
                (last_move_x, last_move_y) = (mx, my);
            }
            start += 1;
            continue;
        }
        let (seg_x, seg_y) = coords[start];
        let end = if (start == count - 1
            || (start + 1 < count && is_style_change(&records[start + 1])))
            && seg_x == last_move_x
            && seg_y == last_move_y
        {
            last_open
        } else {
            start + 1
        };
        let mut end = end;
        while end < count && !is_style_change(&records[end]) {
            if tangent_valid(&records[end], seg_x, seg_y) {
                break;
            }
            end += 1;
        }
        if end >= count {
            break;
        }
        if !is_style_change(&records[end]) {
            rect = add_miter_limit_to_bounds(
                &records[start],
                &records[end],
                miter_limit,
                half_weight,
                rect,
                (x, y),
                (seg_x, seg_y),
            );
        }
        // Java: `start = start > end ? start + 1 : end` (progress guard
        // added for the degenerate single-segment close Java would spin on).
        start = if start > end || end <= start {
            start + 1
        } else {
            end
        };
    }
    rect
}
