#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Java ShapeHelper bounds port: (int) casts and rint semantics are contractual; coordinates are canvas-bounded"
)]
use super::gradient::TwipBounds;
use super::joint::add_joint2_bounds;
use super::tree::FxgNode;

/// Stroke facts the Java bounds pass reads: generic `LineStyle.width`
/// (`rint(weight * 20)`), miter-joint flag, and the miter limit.
pub(crate) struct StrokeMetrics {
    pub(crate) width_twips: i32,
    pub(crate) miter: bool,
    pub(crate) miter_limit: f64,
}

pub(crate) fn rint(v: f64) -> i32 {
    v.round_ties_even() as i32
}

/// First recognized stroke paint node under `<stroke>`, mirroring
/// `paint_for`'s selection.
pub(crate) fn stroke_metrics(node: &FxgNode) -> Option<StrokeMetrics> {
    let stroke = node.children.iter().find(|c| c.name == "stroke")?;
    let paint = stroke.children.iter().find(|c| {
        matches!(
            c.name.as_str(),
            "SolidColorStroke" | "LinearGradientStroke" | "RadialGradientStroke"
        )
    })?;
    let weight = paint
        .attr("weight")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1.0);
    Some(StrokeMetrics {
        width_twips: rint(f64::from(weight) * 20.0),
        miter: paint.attr("joints") == Some("miter"),
        miter_limit: paint
            .attr("miterLimit")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(3.0),
    })
}

/// Java `RectNode`/`EllipseNode.getBounds(records, null)`:
/// `(0, (int)(width*20), 0, (int)(height*20))`, records ignored.
fn dimension_bounds(node: &FxgNode) -> TwipBounds {
    let dim = |k: &str| {
        node.attr(k)
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    (
        0,
        (dim("width") * 20.0) as i32,
        0,
        (dim("height") * 20.0) as i32,
    )
}

pub(crate) fn move_point(rec: &swf::ShapeRecord) -> Option<(i32, i32)> {
    match rec {
        swf::ShapeRecord::StyleChange(data) => data.move_to.map(|p| (p.x.get(), p.y.get())),
        _ => None,
    }
}

fn curve_t_extrema(p0: i32, p1: i32, p2: i32) -> Option<f64> {
    let denom = p0 - 2 * p1 + p2;
    if denom == 0 {
        None
    } else {
        Some(f64::from(p0 - p1) / f64::from(denom))
    }
}

/// Java `ShapeHelper.computeCurveBounds` for one quadratic (twips).
#[allow(
    clippy::similar_names,
    reason = "control/anchor delta parameter pairs mirror the Java signature"
)]
fn compute_curve_bounds(
    x0: i32,
    y0: i32,
    control_dx: i32,
    control_dy: i32,
    anchor_dx: i32,
    anchor_dy: i32,
) -> TwipBounds {
    let x1 = x0 + control_dx;
    let y1 = y0 + control_dy;
    let x2 = x1 + anchor_dx;
    let y2 = y1 + anchor_dy;
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (x0, x0, y0, y0);
    for &(a, b, c, is_x) in &[(x0, x1, x2, true), (y0, y1, y2, false)] {
        match curve_t_extrema(a, b, c) {
            None => {
                x_min = x_min.min(x1);
                y_min = y_min.min(y1);
                x_max = x_max.max(x1);
                y_max = y_max.max(y1);
            }
            Some(t) if (0.0..1.0).contains(&t) => {
                let v = |p0: i32, p1: i32, p2: i32| {
                    (f64::from(p0) * (1.0 - t) * (1.0 - t)
                        + 2.0 * f64::from(p1) * (1.0 - t) * t
                        + f64::from(p2) * t * t) as i32
                };
                let (vx, vy) = (v(x0, x1, x2), v(y0, y1, y2));
                let _ = is_x;
                x_min = x_min.min(vx);
                y_min = y_min.min(vy);
                x_max = x_max.max(vx);
                y_max = y_max.max(vy);
            }
            Some(_) => {}
        }
    }
    (x_min, x_max, y_min, y_max)
}

/// Java `ShapeHelper.getBounds(records, null, stroke)` (no stroke
/// expansion): extrema-aware record walk.
fn records_bounds(records: &[swf::ShapeRecord]) -> TwipBounds {
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (0, 0, 0, 0);
    let (mut x, mut y) = (0, 0);
    let mut first_move = true;
    for rec in records {
        match rec {
            swf::ShapeRecord::StyleChange(_) => {
                if let Some((mx, my)) = move_point(rec) {
                    (x, y) = (mx, my);
                    if first_move {
                        (x_min, x_max, y_min, y_max) = (x, x, y, y);
                        first_move = false;
                    }
                }
            }
            swf::ShapeRecord::StraightEdge { delta } => {
                x += delta.dx.get();
                y += delta.dy.get();
            }
            swf::ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => {
                let (cdx, cdy) = (control_delta.dx.get(), control_delta.dy.get());
                // `curveControlPointInsideCurrentRect`: skip extrema work
                // when the control point's bbox is strictly inside.
                let (cx, cy) = (x + cdx, y + cdy);
                let inside = x_min < x.min(cx)
                    && x_max > x.max(cx)
                    && y_min < y.min(cy)
                    && y_max > y.max(cy);
                if !inside {
                    let b = compute_curve_bounds(
                        x,
                        y,
                        cdx,
                        cdy,
                        anchor_delta.dx.get(),
                        anchor_delta.dy.get(),
                    );
                    x_min = x_min.min(b.0);
                    x_max = x_max.max(b.1);
                    y_min = y_min.min(b.2);
                    y_max = y_max.max(b.3);
                }
                x += cdx + anchor_delta.dx.get();
                y += cdy + anchor_delta.dy.get();
            }
        }
        if x < x_min {
            x_min = x;
        }
        if y < y_min {
            y_min = y;
        }
        if x > x_max {
            x_max = x;
        }
        if y > y_max {
            y_max = y;
        }
    }
    (x_min, x_max, y_min, y_max)
}

/// Edge bounds (shape outline, no stroke) for a leaf.
pub(crate) fn edge_bounds(node: &FxgNode, records: &[swf::ShapeRecord]) -> TwipBounds {
    match node.name.as_str() {
        "Rect" | "Ellipse" => dimension_bounds(node),
        _ => records_bounds(records),
    }
}

/// Java `ShapeHelper.getStrokeExtents`: symmetric extent of half the
/// generic line width (a zero width draws at hairline 1px = 10 twips).
fn stroke_extents(width_twips: i32) -> (i32, i32) {
    if width_twips == 0 {
        (rint(-0.5 * 20.0), rint(0.5 * 20.0))
    } else {
        (
            rint(-f64::from(width_twips) * 0.5),
            rint(f64::from(width_twips) * 0.5),
        )
    }
}

/// Shape bounds including stroke paint: `Rect`/`Ellipse` inflate by
/// `rint(max(20, width)/2)` (their `getBounds` override); other leaves
/// inflate by the stroke extents and then take miter joints into
/// account (`ShapeHelper.getBounds` with a line style).
pub(crate) fn shape_bounds(
    node: &FxgNode,
    records: &[swf::ShapeRecord],
    edge: TwipBounds,
) -> TwipBounds {
    let Some(metrics) = stroke_metrics(node) else {
        return edge;
    };
    match node.name.as_str() {
        "Rect" | "Ellipse" => {
            let half = rint(f64::from(metrics.width_twips.max(20)) / 2.0);
            (edge.0 - half, edge.1 + half, edge.2 - half, edge.3 + half)
        }
        _ => {
            let (ext_min, ext_max) = stroke_extents(metrics.width_twips);
            let inflated = (
                edge.0 - ext_max,
                edge.1 + ext_max,
                edge.2 - ext_max,
                edge.3 + ext_max,
            );
            if records.len() < 2 || !metrics.miter {
                return inflated;
            }
            let half_weight = f64::from(ext_max - ext_min) / 2.0;
            add_joint2_bounds(records, metrics.miter_limit, half_weight, inflated)
        }
    }
}
