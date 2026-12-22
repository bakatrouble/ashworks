// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.PathArea`.
//!
//! Deviation: Java operates on `java.awt.Shape`
//! through a `FlatteningPathIterator` (flatness
//! 0.5, subdivision limit 10); the port operates
//! on explicit `PathSegment` lists and flattens
//! quadratic/cubic segments by midpoint
//! subdivision to the same flatness bound
//! (control-point distance to the chord; AWT's
//! exact flatness metric differs in the last
//! ulp, which only moves flattened vertices
//! along the curve, not the orientation
//! outcome).

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;

/// One path segment (Java `PathIterator`
/// segment kinds consumed by `PathArea`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    /// Move-to (Java `SEG_MOVETO`).
    MoveTo(Point2d),
    /// Line-to (Java `SEG_LINETO`).
    LineTo(Point2d),
    /// Quadratic curve-to (Java `SEG_QUADTO`).
    QuadTo(Point2d, Point2d),
    /// Cubic curve-to (Java `SEG_CUBICTO`).
    CubicTo(Point2d, Point2d, Point2d),
    /// Close (Java `SEG_CLOSE`).
    Close,
}

/// Subpath orientation (Java `Orientation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Signed area positive (Java `CLOCKWISE`).
    Clockwise,
    /// Signed area negative (Java
    /// `COUNTER_CLOCKWISE`).
    CounterClockwise,
    /// Zero-area closed ring (Java `DEGENERATE`).
    Degenerate,
    /// Subpath without close (Java `OPEN_CONTOUR`).
    OpenContour,
}

const FLATNESS: f64 = 0.5;
const LIMIT: u32 = 10;

fn control_distance_quad(p0: Point2d, p1: Point2d, p2: Point2d) -> f64 {
    // Distance from control point to the chord line.
    let dx = p2.x - p0.x;
    let dy = p2.y - p0.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return p1.distance(&p0);
    }
    ((p1.x - p0.x) * dy - (p1.y - p0.y) * dx).abs() / len
}

fn flatten_quad(p0: Point2d, p1: Point2d, p2: Point2d, depth: u32, out: &mut Vec<Point2d>) {
    if depth >= LIMIT || control_distance_quad(p0, p1, p2) <= FLATNESS {
        out.push(p2);
        return;
    }
    let alpha = Point2d::new(f64::midpoint(p0.x, p1.x), f64::midpoint(p0.y, p1.y));
    let beta = Point2d::new(f64::midpoint(p1.x, p2.x), f64::midpoint(p1.y, p2.y));
    let middle_val = Point2d::new(
        f64::midpoint(alpha.x, beta.x),
        f64::midpoint(alpha.y, beta.y),
    );
    flatten_quad(p0, alpha, middle_val, depth + 1, out);
    flatten_quad(middle_val, beta, p2, depth + 1, out);
}

fn flatten_cubic(
    p0: Point2d,
    p1: Point2d,
    p2: Point2d,
    p3: Point2d,
    depth: u32,
    out: &mut Vec<Point2d>,
) {
    // Flat when both control points sit within
    // the bound of the chord (AWT uses a related
    // max-deviation measure).
    let flat = control_distance_quad(p0, p1, p3) <= FLATNESS
        && control_distance_quad(p0, p2, p3) <= FLATNESS;
    if depth >= LIMIT || flat {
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
    flatten_cubic(p0, alpha, delta, middle_val, depth + 1, out);
    flatten_cubic(middle_val, epsilon, gamma, p3, depth + 1, out);
}

/// Flattens segments to move/line/close points
/// (Java `FlatteningPathIterator` output fed to
/// the orientation walk).
fn flatten(segments: &[PathSegment]) -> Vec<PathSegment> {
    let mut out: Vec<PathSegment> = Vec::new();
    let mut current = Point2d::new(0.0, 0.0);
    for seg in segments {
        match *seg {
            PathSegment::MoveTo(pt) => {
                out.push(PathSegment::MoveTo(pt));
                current = pt;
            }
            PathSegment::LineTo(pt) => {
                out.push(PathSegment::LineTo(pt));
                current = pt;
            }
            PathSegment::QuadTo(ctrl, end) => {
                let mut pts: Vec<Point2d> = Vec::new();
                flatten_quad(current, ctrl, end, 0, &mut pts);
                for pt in pts {
                    out.push(PathSegment::LineTo(pt));
                }
                current = end;
            }
            PathSegment::CubicTo(c1, c2, end) => {
                let mut pts: Vec<Point2d> = Vec::new();
                flatten_cubic(current, c1, c2, end, 0, &mut pts);
                for pt in pts {
                    out.push(PathSegment::LineTo(pt));
                }
                current = end;
            }
            PathSegment::Close => out.push(PathSegment::Close),
        }
    }
    out
}

fn orientation_of_closed_ring(pts: &[Point2d]) -> (Orientation, f64) {
    if pts.len() < 3 {
        return (Orientation::Degenerate, 0.0);
    }
    let mut area2 = 0.0;
    let term_count = pts.len();
    for outer_idx in 0..term_count {
        let alpha = &pts[outer_idx];
        let beta = &pts[(outer_idx + 1) % term_count];
        area2 += (alpha.x * beta.y) - (beta.x * alpha.y);
    }
    let eps = 1e-9;
    if area2.abs() <= eps {
        return (Orientation::Degenerate, 0.0);
    }
    let orientation = if area2 > 0.0 {
        Orientation::Clockwise
    } else {
        Orientation::CounterClockwise
    };
    (orientation, (area2 / 2.0).abs())
}

/// Orientations per closed subpath in drawing
/// order (Java `orientations`); open contours
/// report `OpenContour` with area 0 once.
pub fn orientations(segments: &[PathSegment], result: &mut Vec<Orientation>, areas: &mut Vec<f64>) {
    let flat = flatten(segments);
    let mut current: Vec<Point2d> = Vec::new();
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    let mut last = Point2d::new(0.0, 0.0);
    for seg in &flat {
        match *seg {
            PathSegment::MoveTo(pt) => {
                if !current.is_empty() {
                    result.push(Orientation::OpenContour);
                    areas.push(0.0);
                    current.clear();
                }
                start_x = pt.x;
                start_y = pt.y;
                last = pt;
                current.push(pt);
            }
            PathSegment::LineTo(pt) => {
                last = pt;
                current.push(pt);
            }
            PathSegment::Close => {
                if !current.is_empty() {
                    let (orientation, area) = orientation_of_closed_ring(&current);
                    result.push(orientation);
                    areas.push(area);
                    current.clear();
                }
                last = Point2d::new(start_x, start_y);
            }
            PathSegment::QuadTo(_, _) | PathSegment::CubicTo(_, _, _) => {
                // Unreachable post-flattening (Java
                // throws IllegalStateException here).
            }
        }
    }
    let _ = last;
    if !current.is_empty() {
        result.push(Orientation::OpenContour);
        areas.push(0.0);
    }
}

/// First closed-ring orientation (Java
/// `orientationSingleClosed`).
#[must_use]
pub fn orientation_single_closed(segments: &[PathSegment]) -> (Orientation, f64) {
    let mut result: Vec<Orientation> = Vec::new();
    let mut areas: Vec<f64> = Vec::new();
    orientations(segments, &mut result, &mut areas);
    if result.is_empty() {
        return (Orientation::Degenerate, 0.0);
    }
    for (outer_idx, orientation) in result.iter().enumerate() {
        if *orientation != Orientation::OpenContour {
            return (*orientation, areas[outer_idx]);
        }
    }
    (Orientation::OpenContour, 0.0)
}

/// Segments for edge contours (move + lines/
/// quads + close per contour; adapter for the
/// shape-fixer callers that hold `BezierEdge`
/// lists instead of an AWT `Shape`).
#[must_use]
pub fn segments_from_edges(contours: &[Vec<BezierEdge>]) -> Vec<PathSegment> {
    let mut segments: Vec<PathSegment> = Vec::new();
    for contour in contours {
        if contour.is_empty() {
            continue;
        }
        segments.push(PathSegment::MoveTo(*contour[0].get_begin_point()));
        for edge in contour {
            if edge.points.len() == 3 {
                segments.push(PathSegment::QuadTo(edge.points[1], edge.points[2]));
            } else {
                segments.push(PathSegment::LineTo(*edge.get_end_point()));
            }
        }
        segments.push(PathSegment::Close);
    }
    segments
}

/// Orientation for one closed edge contour
/// (adapter over `orientationSingleClosed`).
#[must_use]
pub fn orientation_single_closed_edges(contour: &[BezierEdge]) -> (Orientation, f64) {
    let contours = [contour.to_vec()];
    let segments = segments_from_edges(&contours);
    orientation_single_closed(&segments)
}
