// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.Distances`.
//!
//! Deviation: Java builds an AWT `Area`
//! (even-odd boolean over a `GeneralPath`) and
//! samples its normalized boundary; the port
//! samples the batch path boundary directly
//! (identical point sets for simple batches,
//! which is what `MorphShapeFixer` feeds).
//! Curve flattening uses midpoint subdivision
//! to flatness 0.1 (AWT `Area` path iterator
//! flatness), then 1.0-spaced sampling along
//! segments exactly as upstream.

use super::bezier_edge::BezierEdge;
use super::point2d::Point2d;

/// Distance helpers (Java stateless class).
#[derive(Debug, Clone, Copy, Default)]
pub struct Distances;

const FLATNESS: f64 = 0.1;
const SPACING: f64 = 1.0;

fn quad_flatness(p0: Point2d, p1: Point2d, p2: Point2d) -> f64 {
    let dx = p2.x - p0.x;
    let dy = p2.y - p0.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return p1.distance(&p0);
    }
    ((p1.x - p0.x) * dy - (p1.y - p0.y) * dx).abs() / len
}

fn flatten_quad(p0: Point2d, p1: Point2d, p2: Point2d, depth: u32, out: &mut Vec<Point2d>) {
    if depth >= 24 || quad_flatness(p0, p1, p2) <= FLATNESS {
        out.push(p2);
        return;
    }
    let mid =
        |a: Point2d, b: Point2d| Point2d::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y));
    let a = mid(p0, p1);
    let b = mid(p1, p2);
    let m = mid(a, b);
    flatten_quad(p0, a, m, depth + 1, out);
    flatten_quad(m, b, p2, depth + 1, out);
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Java (int) cast of the step count; segment lengths fit i64"
)]
fn add_line_points(points: &mut Vec<Point2d>, x1: f64, y1: f64, x2: f64, y2: f64, spacing: f64) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let steps = ((dx * dx + dy * dy).sqrt() / spacing).ceil() as i64;
    let steps = steps.max(1);
    for step in 1..=steps {
        #[expect(
            clippy::cast_precision_loss,
            reason = "sample step count fits f64 exactly for batch sizes here"
        )]
        let current_f = step as f64;
        #[expect(
            clippy::cast_precision_loss,
            reason = "sample step count fits f64 exactly for batch sizes here"
        )]
        let total_f = steps as f64;
        points.push(Point2d::new(
            x1 + current_f * dx / total_f,
            y1 + current_f * dy / total_f,
        ));
    }
}

/// Boundary sample points for one batch (Java
/// `batchToArea` + `getAreaPoints`).
fn area_points(batch: &[BezierEdge]) -> Vec<Point2d> {
    let mut points: Vec<Point2d> = Vec::new();
    if batch.is_empty() {
        return points;
    }
    // Flattened polyline of the closed batch path.
    let mut polyline: Vec<Point2d> = Vec::new();
    let begin = *batch[0].get_begin_point();
    polyline.push(begin);
    let mut current = begin;
    for edge in batch {
        if edge.points.len() == 3 {
            let mut flat: Vec<Point2d> = Vec::new();
            flatten_quad(current, edge.points[1], edge.points[2], 0, &mut flat);
            for pt in flat {
                polyline.push(pt);
            }
        } else {
            polyline.push(*edge.get_end_point());
        }
        current = *edge.get_end_point();
    }
    // MOVETO point, then spaced line samples, then close back to begin.
    points.push(begin);
    let mut prev = begin;
    for pt in polyline.iter().skip(1) {
        add_line_points(&mut points, prev.x, prev.y, pt.x, pt.y, SPACING);
        prev = *pt;
    }
    add_line_points(&mut points, prev.x, prev.y, begin.x, begin.y, SPACING);
    points
}

fn area_dist(points1: &[Point2d], points2: &[Point2d]) -> f64 {
    let mut max_dist = 0.0;
    for p in points1 {
        let mut dist = f64::MAX;
        for p2 in points2 {
            let d = p.distance(p2);
            if d < dist {
                dist = d;
            }
        }
        if dist > max_dist {
            max_dist = dist;
        }
    }
    max_dist
}

impl Distances {
    /// Symmetric batch distance (Java
    /// `getBatchDistance`).
    #[must_use]
    pub fn get_batch_distance(batch1: &[BezierEdge], batch2: &[BezierEdge]) -> f64 {
        let points1 = area_points(batch1);
        let points2 = area_points(batch2);
        area_dist(&points1, &points2).max(area_dist(&points2, &points1))
    }
}
