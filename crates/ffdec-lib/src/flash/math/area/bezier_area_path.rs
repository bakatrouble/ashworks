// SPDX-License-Identifier: LGPL-3.0-or-later
//! `pathToCurves` + flattening helpers split
//! from `bezier_area.rs` (Java `BezierArea`
//! static `pathToCurves` and the
//! `FlatteningPathIterator` approximation
//! documented in `bezier_area`).

#![expect(
    clippy::similar_names,
    reason = "exact comparison by design at these sites"
)]

use std::rc::Rc;

use super::WindingRule;
use super::area_op::{AreaOp, AreaOpKind};
use super::curve::Curve;
use crate::flash::math::point2d::Point2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// Flattens quad/cubic segments to lines at
/// `flatness` (Java `FlatteningPathIterator`
/// approximation: midpoint subdivision until
/// the control-to-chord distance fits).
pub(super) fn flatten_segments(segments: &[PathSegment], flatness: f64) -> Vec<PathSegment> {
    let mut out: Vec<PathSegment> = Vec::new();
    let mut current = Point2d::new(0.0, 0.0);
    for seg in segments {
        match *seg {
            PathSegment::QuadTo(ctrl, end) => {
                let mut pts: Vec<Point2d> = Vec::new();
                flatten_quad(current, ctrl, end, flatness, 0, &mut pts);
                for pt in pts {
                    out.push(PathSegment::LineTo(pt));
                }
                current = end;
            }
            PathSegment::CubicTo(c1, c2, end) => {
                let mut pts: Vec<Point2d> = Vec::new();
                flatten_cubic(current, c1, c2, end, flatness, 0, &mut pts);
                for pt in pts {
                    out.push(PathSegment::LineTo(pt));
                }
                current = end;
            }
            other => {
                if let PathSegment::MoveTo(pt) | PathSegment::LineTo(pt) = other {
                    current = pt;
                }
                out.push(other);
            }
        }
    }
    out
}

fn control_distance(p0: Point2d, p1: Point2d, p2: Point2d) -> f64 {
    let dx = p2.x - p0.x;
    let dy = p2.y - p0.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return p1.distance(&p0);
    }
    ((p1.x - p0.x) * dy - (p1.y - p0.y) * dx).abs() / len
}

fn flatten_quad(
    p0: Point2d,
    p1: Point2d,
    p2: Point2d,
    flatness: f64,
    depth: u32,
    out: &mut Vec<Point2d>,
) {
    if depth >= 24 || control_distance(p0, p1, p2) <= flatness {
        out.push(p2);
        return;
    }
    let mid = |alpha: Point2d, beta: Point2d| {
        Point2d::new(
            f64::midpoint(alpha.x, beta.x),
            f64::midpoint(alpha.y, beta.y),
        )
    };
    let alpha = mid(p0, p1);
    let beta = mid(p1, p2);
    let middle_val = mid(alpha, beta);
    flatten_quad(p0, alpha, middle_val, flatness, depth + 1, out);
    flatten_quad(middle_val, beta, p2, flatness, depth + 1, out);
}

fn flatten_cubic(
    p0: Point2d,
    p1: Point2d,
    p2: Point2d,
    p3: Point2d,
    flatness: f64,
    depth: u32,
    out: &mut Vec<Point2d>,
) {
    let flat = control_distance(p0, p1, p3) <= flatness && control_distance(p0, p2, p3) <= flatness;
    if depth >= 24 || flat {
        out.push(p3);
        return;
    }
    let mid = |alpha: Point2d, beta: Point2d| {
        Point2d::new(
            f64::midpoint(alpha.x, beta.x),
            f64::midpoint(alpha.y, beta.y),
        )
    };
    let alpha = mid(p0, p1);
    let beta = mid(p1, p2);
    let gamma = mid(p2, p3);
    let delta = mid(alpha, beta);
    let epsilon = mid(beta, gamma);
    let middle_val = mid(delta, epsilon);
    flatten_cubic(p0, alpha, delta, middle_val, flatness, depth + 1, out);
    flatten_cubic(middle_val, epsilon, gamma, p3, flatness, depth + 1, out);
}

/// Path segments to curves (Java static
/// `pathToCurves`).
pub(super) fn path_to_curves(segments: &[PathSegment], winding: WindingRule) -> Vec<Rc<Curve>> {
    let mut curves: Vec<Rc<Curve>> = Vec::new();
    let (mut movx, mut movy, mut curx, mut cury) = (0.0, 0.0, 0.0, 0.0);
    for seg in segments {
        match *seg {
            PathSegment::MoveTo(pt) => {
                Curve::insert_line(&mut curves, curx, cury, movx, movy);
                curx = pt.x;
                movx = pt.x;
                cury = pt.y;
                movy = pt.y;
                Curve::insert_move(&mut curves, movx, movy);
            }
            PathSegment::LineTo(pt) => {
                Curve::insert_line(&mut curves, curx, cury, pt.x, pt.y);
                curx = pt.x;
                cury = pt.y;
            }
            PathSegment::QuadTo(ctrl, end) => {
                let coords = [ctrl.x, ctrl.y, end.x, end.y];
                Curve::insert_quad(&mut curves, curx, cury, &coords);
                curx = end.x;
                cury = end.y;
            }
            PathSegment::CubicTo(c1, c2, end) => {
                let coords = [c1.x, c1.y, c2.x, c2.y, end.x, end.y];
                Curve::insert_cubic(&mut curves, curx, cury, &coords);
                curx = end.x;
                cury = end.y;
            }
            PathSegment::Close => {
                Curve::insert_line(&mut curves, curx, cury, movx, movy);
                curx = movx;
                cury = movy;
            }
        }
    }
    Curve::insert_line(&mut curves, curx, cury, movx, movy);
    let kind = match winding {
        WindingRule::EvenOdd => AreaOpKind::EoWind,
        WindingRule::NonZero => AreaOpKind::NzWind,
    };
    AreaOp::new(kind).calculate(&curves, &[])
}
