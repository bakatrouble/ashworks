// SPDX-License-Identifier: LGPL-3.0-or-later
//! `fixHolesAndAntiClockwise` split from
//! `morph_shape_fixer.rs` (Java
//! `MorphShapeFixer`).
//!
//! Java `GeneralPath.contains` sampling ports
//! onto `BezierArea` even-odd containment over
//! the combined same-fill path; the
//! random-probe block is dead code upstream
//! (commented out) and is not ported.

use std::collections::HashSet;

use crate::flash::math::area::{BezierArea, WindingRule};
use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// One closed batch carved out of a shape
/// (Java `closedShapes`/`closedShapesI`/
/// `closedShapesJ` parallel lists).
#[derive(Debug, Clone)]
pub(super) struct ClosedBatch {
    /// Batch edges (cloned at collection time;
    /// Java holds the same edge objects).
    pub edges: Vec<BezierEdge>,
    /// Owning shape index (Java `closedShapesI`).
    pub shape_i: usize,
    /// Start edge index in the shape (Java
    /// `closedShapesJ`).
    pub shape_j: usize,
}

/// Collects closed batches (Java batching loop
/// shared verbatim by `fixHolesAndAntiClockwise`
/// and `mergeSimilar`).
pub(super) fn collect_closed_batches(
    shapes: &[Vec<BezierEdge>],
    fill_styles0: &[i32],
    line_styles: &[i32],
    layers: &[i32],
) -> (Vec<ClosedBatch>, Vec<i32>, Vec<i32>, Vec<i32>) {
    let mut batches: Vec<ClosedBatch> = Vec::new();
    let mut closed_fill: Vec<i32> = Vec::new();
    let mut closed_line: Vec<i32> = Vec::new();
    let mut closed_layers: Vec<i32> = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        let mut last_move_to: Option<Point2d> = None;
        let mut last_edge: Option<BezierEdge> = None;
        let mut move_to_index = 0_usize;
        let mut batch: Vec<BezierEdge> = Vec::new();
        for (j, be) in shape.iter().enumerate() {
            batch.push(be.clone());
            if last_move_to.is_some_and(|mt| be.get_end_point() == &mt) {
                {
                    closed_fill.push(fill_styles0[i]);
                    closed_line.push(line_styles[i]);
                    closed_layers.push(layers[i]);
                    batches.push(ClosedBatch {
                        edges: std::mem::take(&mut batch),
                        shape_i: i,
                        shape_j: move_to_index,
                    });
                    move_to_index = j + 1;
                    last_move_to = Some(*be.get_end_point());
                }
            }
            if let Some(prev) = &last_edge {
                if prev.get_end_point() != be.get_begin_point() {
                    last_move_to = Some(*be.get_begin_point());
                    move_to_index = j;
                }
            } else {
                last_move_to = Some(*be.get_begin_point());
            }
            last_edge = Some(be.clone());
        }
    }
    (batches, closed_fill, closed_line, closed_layers)
}

/// Hole detection + anti-clockwise reversal
/// (Java `fixHolesAndAntiClockwise`).
pub(super) fn fix_holes_and_anti_clockwise(
    shapes: &mut Vec<Vec<BezierEdge>>,
    fill_styles0: &mut Vec<i32>,
    fill_styles1: &mut Vec<i32>,
    line_styles: &mut Vec<i32>,
    layers: &mut Vec<i32>,
) {
    let (mut closed_shapes, closed_fill, _, _) =
        collect_closed_batches(shapes, fill_styles0, line_styles, layers);
    let mut closed_holes: HashSet<usize> = HashSet::new();

    // Reversing anti-clockwise batches in place.
    fix_holes_reverse_batches(shapes, &closed_shapes);

    // Group closed batches by fill0 (LinkedHashMap order = first-seen).
    let fill_groups = fix_holes_fill_groups(&closed_fill);
    for (_, group) in &fill_groups {
        fix_holes_group_holes(group, &closed_shapes, &mut closed_holes);
    }

    fix_holes_extract(
        shapes,
        fill_styles0,
        fill_styles1,
        line_styles,
        layers,
        &mut closed_shapes,
        &closed_holes,
    );
}

/// Hole extraction phase of [`fix_holes_and_anti_clockwise`].
fn fix_holes_extract(
    shapes: &mut Vec<Vec<BezierEdge>>,
    fill_styles0: &mut Vec<i32>,
    fill_styles1: &mut Vec<i32>,
    line_styles: &mut Vec<i32>,
    layers: &mut Vec<i32>,
    closed_shapes: &mut [ClosedBatch],
    closed_holes: &HashSet<usize>,
) {
    for i in (0..closed_shapes.len()).rev() {
        if closed_holes.contains(&i) {
            let batch = closed_shapes[i].clone();
            let shape_list = &mut shapes[batch.shape_i];
            let to = batch.shape_j + batch.edges.len() - 1;
            for j in (batch.shape_j..=to).rev() {
                shape_list.remove(j);
            }
            shapes.insert(batch.shape_i + 1, batch.edges.clone());
            closed_shapes[i].edges = Vec::new();
            fill_styles0.insert(batch.shape_i + 1, 0);
            let moved_fill = fill_styles0[batch.shape_i];
            fill_styles1.insert(batch.shape_i + 1, moved_fill);
            let moved_line = line_styles[batch.shape_i];
            line_styles.insert(batch.shape_i + 1, moved_line);
            let moved_layer = layers[batch.shape_i];
            layers.insert(batch.shape_i + 1, moved_layer);
        }
    }
}

/// Anti-clockwise reversal phase of
/// [`fix_holes_and_anti_clockwise`].
fn fix_holes_reverse_batches(shapes: &mut [Vec<BezierEdge>], closed_shapes: &[ClosedBatch]) {
    for batch in closed_shapes {
        if batch.edges.is_empty() {
            continue;
        }
        let mut points: Vec<Point2d> = Vec::new();
        points.push(*batch.edges[0].get_begin_point());
        for be in &batch.edges {
            if be.points.len() == 3 {
                points.push(be.points[1]);
            }
            points.push(*be.get_end_point());
        }
        let mut sum = 0.0;
        for j in 0..points.len() {
            let p1 = &points[j];
            let p2 = &points[(j + 1) % points.len()];
            sum += p1.x * p2.y - p2.x * p1.y;
        }
        if sum < 0.0 {
            let rev: Vec<BezierEdge> = batch.edges.iter().rev().map(BezierEdge::reverse).collect();
            for (offset, edge) in rev.into_iter().enumerate() {
                let target = &mut shapes[batch.shape_i][batch.shape_j + offset];
                *target = edge;
            }
        }
    }
}

/// Fill-group phase of [`fix_holes_and_anti_clockwise`].
fn fix_holes_fill_groups(closed_fill: &[i32]) -> Vec<(i32, Vec<usize>)> {
    let mut fill_groups: Vec<(i32, Vec<usize>)> = Vec::new();
    for (i, fs) in closed_fill.iter().enumerate() {
        if *fs != 0 {
            if let Some((_, group)) = fill_groups.iter_mut().find(|(k, _)| k == fs) {
                group.push(i);
            } else {
                fill_groups.push((*fs, vec![i]));
            }
        }
    }
    fill_groups
}

/// Hole detection of one fill group.
fn fix_holes_group_holes(
    group: &[usize],
    closed_shapes: &[ClosedBatch],
    closed_holes: &mut HashSet<usize>,
) {
    // Combined even-odd path of the whole group.
    let mut combined_segments: Vec<PathSegment> = Vec::new();
    let mut closed_paths: Vec<(usize, Vec<PathSegment>)> = Vec::new();
    for &i in group {
        let closed = &closed_shapes[i].edges;
        if closed.is_empty() {
            continue;
        }
        let mut is_empty = true;
        let mut own_segments: Vec<PathSegment> = Vec::new();
        own_segments.push(PathSegment::MoveTo(*closed[0].get_begin_point()));
        combined_segments.push(PathSegment::MoveTo(*closed[0].get_begin_point()));
        for be in closed {
            if be.is_empty() {
                continue;
            }
            is_empty = false;
            if be.points.len() == 3 {
                own_segments.push(PathSegment::QuadTo(be.points[1], be.points[2]));
                combined_segments.push(PathSegment::QuadTo(be.points[1], be.points[2]));
            } else {
                own_segments.push(PathSegment::LineTo(*be.get_end_point()));
                combined_segments.push(PathSegment::LineTo(*be.get_end_point()));
            }
        }
        own_segments.push(PathSegment::Close);
        combined_segments.push(PathSegment::Close);
        if !is_empty {
            closed_paths.push((i, own_segments));
        }
    }
    let combined_area = BezierArea::from_path(&combined_segments, WindingRule::EvenOdd);
    for (index, region_segments) in &closed_paths {
        let region_area = BezierArea::from_path(region_segments, WindingRule::EvenOdd);
        let bounds = region_area.get_bounds2d();
        let center_x = bounds.min_x() + bounds.width() / 2.0;
        let center_y = bounds.min_y() + bounds.height() / 2.0;
        let mut num_points = 0_i32;
        let mut num_contains = 0_i32;
        let mut num_not_contains = 0_i32;
        let mut x = 0.0;
        let mut y = 0.0;
        for seg in region_segments {
            match *seg {
                PathSegment::MoveTo(pt) | PathSegment::LineTo(pt) => {
                    x = pt.x;
                    y = pt.y;
                }
                PathSegment::QuadTo(_, end) | PathSegment::CubicTo(_, _, end) => {
                    x = end.x;
                    y = end.y;
                }
                PathSegment::Close => {}
            }
            num_points += 1;
            let p = ((center_x - x) * (center_x - x) + (center_y - y) * (center_y - y)).sqrt();
            let x1 = (center_x - x) * 0.1 / p;
            let y1 = (center_y - y) * 0.1 / p;
            if combined_area.contains(x + x1, y + y1) {
                num_contains += 1;
            } else {
                num_not_contains += 1;
            }
            if num_points == 4 {
                break;
            }
        }
        if num_not_contains > num_contains {
            closed_holes.insert(*index);
        }
    }
}
