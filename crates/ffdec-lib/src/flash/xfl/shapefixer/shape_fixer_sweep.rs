// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sweep-line overlap detection split from
//! `shape_fixer.rs` (Java `ShapeFixer` inner
//! `BezierEdgeWrapper`/`Event`/`Sweep` +
//! `handleBewList`/`detectOverlappingEdges`/
//! `normalizeEdges`).

#![expect(
    clippy::float_cmp,
    reason = "collinearity tests use the exact zero cross product of copied edge vectors"
)]

use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::java_round;
use crate::flash::math::point2d::{Point2d, Rect2d};

#[derive(Debug)]
struct Bew {
    edge: BezierEdge,
    layer: i32,
    shape_index: usize,
    edge_index: usize,
}

impl Bew {
    fn bbox(&self) -> Rect2d {
        self.edge.bbox()
    }

    fn compare_source_order(a: &Rc<Bew>, b: &Rc<Bew>) -> Ordering {
        a.shape_index
            .cmp(&b.shape_index)
            .then_with(|| a.edge_index.cmp(&b.edge_index))
    }
}

#[derive(Debug)]
struct Event {
    is_end: bool,
    x: f64,
    bew: Rc<Bew>,
}

fn sweep_split_points(bews: &[Rc<Bew>]) -> HashMap<usize, Vec<f64>> {
    // Events ordered by (x, START before END, source order).
    let mut events: Vec<Event> = Vec::with_capacity(bews.len() * 2);
    for bew in bews {
        events.push(Event {
            is_end: false,
            x: bew.bbox().min_x(),
            bew: Rc::clone(bew),
        });
        events.push(Event {
            is_end: true,
            x: bew.bbox().max_x(),
            bew: Rc::clone(bew),
        });
    }
    events.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then_with(|| a.is_end.cmp(&b.is_end))
            .then_with(|| Bew::compare_source_order(&a.bew, &b.bew))
    });
    let mut status: Vec<Rc<Bew>> = Vec::new();
    let mut split_points: HashMap<usize, Vec<f64>> = HashMap::new();
    let mut split_order: Vec<usize> = Vec::new();
    let mut key_of = |bew: &Rc<Bew>| -> usize { Rc::as_ptr(bew) as usize };
    for ev in &events {
        if ev.is_end {
            status.retain(|other| !Rc::ptr_eq(other, &ev.bew));
        } else {
            let max_y = ev.bew.bbox().max_y();
            let candidates: Vec<Rc<Bew>> = status
                .iter()
                .filter(|other| other.bbox().min_y() <= max_y)
                .cloned()
                .collect();
            for other in candidates {
                check_pair(
                    &ev.bew,
                    &other,
                    &mut split_points,
                    &mut split_order,
                    &mut key_of,
                );
            }
            status.push(Rc::clone(&ev.bew));
        }
    }
    split_points
}

fn check_pair(
    e1: &Rc<Bew>,
    e2: &Rc<Bew>,
    split_points: &mut HashMap<usize, Vec<f64>>,
    split_order: &mut Vec<usize>,
    key_of: &mut dyn FnMut(&Rc<Bew>) -> usize,
) {
    let (mut t1_ref, mut t2_ref, mut int_point) = (Vec::new(), Vec::new(), Vec::new());
    if !e1
        .edge
        .intersects(&e2.edge, &mut t1_ref, &mut t2_ref, &mut int_point)
    {
        return;
    }
    for (bew, ts) in [(e1, &t1_ref), (e2, &t2_ref)] {
        let key = key_of(bew);
        split_points
            .entry(key)
            .or_default()
            .extend(ts.iter().copied());
    }
    let _ = split_order;
}

fn handle_bew_list(bew_list: &[Rc<Bew>], shapes: &mut [Vec<BezierEdge>], was_small: bool) {
    // Group by layer (Java groupingBy; group order
    // is irrelevant because groups touch disjoint
    // edges).
    let mut by_layer: HashMap<i32, Vec<Rc<Bew>>> = HashMap::new();
    for bew in bew_list {
        by_layer.entry(bew.layer).or_default().push(Rc::clone(bew));
    }
    for entry in by_layer.values() {
        handle_layer(entry, shapes, was_small);
    }
}

fn handle_layer(entry: &[Rc<Bew>], shapes: &mut [Vec<BezierEdge>], was_small: bool) {
    let mut to_ignore: Vec<usize> = Vec::new();
    let mut existing: HashMap<BezierEdge, Rc<Bew>> = HashMap::new();
    for bew in entry {
        let rev = bew.edge.reverse();
        if let Some(prev) = existing.get(&bew.edge) {
            to_ignore.push(Rc::as_ptr(prev) as usize);
        }
        existing.insert(bew.edge.clone(), Rc::clone(bew));
        if let Some(prev) = existing.get(&rev) {
            to_ignore.push(Rc::as_ptr(prev) as usize);
        }
        existing.insert(rev, Rc::clone(bew));
    }
    let active: Vec<Rc<Bew>> = entry
        .iter()
        .filter(|bew| !to_ignore.contains(&(Rc::as_ptr(bew) as usize)))
        .cloned()
        .collect();
    let split_points = sweep_split_points(&active);
    let mut splitted: Vec<Rc<Bew>> = Vec::new();
    {
        let mut seen: Vec<usize> = Vec::new();
        for bew in &active {
            let key = Rc::as_ptr(bew) as usize;
            if split_points.contains_key(&key) && !seen.contains(&key) {
                seen.push(key);
                splitted.push(Rc::clone(bew));
            }
        }
    }
    splitted.sort_by(Bew::compare_source_order);
    let mut rounding_divisor = if was_small { 2.0 } else { 100.0 };
    let mut split_edges: Vec<(Rc<Bew>, Vec<BezierEdge>)> = Vec::new();
    for bew in &splitted {
        let key = Rc::as_ptr(bew) as usize;
        let mut split_t = split_points.get(&key).cloned().unwrap_or_default();
        split_t.sort_by(f64::total_cmp);
        let real_split_t: Vec<f64> = split_t
            .into_iter()
            .filter(|t| *t != 0.0 && *t != 1.0)
            .collect();
        if !real_split_t.is_empty() {
            let parts = bew.edge.split_list(&real_split_t);
            if was_small && has_collapsed_junctions(&parts) {
                rounding_divisor = 256.0;
            }
            split_edges.push((Rc::clone(bew), parts));
        }
    }
    for (bew, parts) in split_edges.iter().rev() {
        let shape = &mut shapes[bew.shape_index];
        if bew.edge_index >= shape.len() {
            continue;
        }
        shape.remove(bew.edge_index);
        let mut pos = 0_usize;
        for part in parts {
            let mut rounded = part.clone();
            rounded.round_n(rounding_divisor);
            if rounded.is_empty() {
                continue;
            }
            shape.insert(bew.edge_index + pos, rounded);
            pos += 1;
        }
    }
}

fn rounded_point(point: &Point2d, divisor: f64) -> Point2d {
    Point2d::new(
        java_round(point.x * divisor) / divisor,
        java_round(point.y * divisor) / divisor,
    )
}

fn has_collapsed_junctions(parts: &[BezierEdge]) -> bool {
    let mut junctions: HashMap<Point2d, Point2d> = HashMap::new();
    let mut points: Vec<Point2d> = Vec::new();
    if parts.is_empty() {
        return false;
    }
    points.push(*parts[0].get_begin_point());
    for part in parts {
        points.push(*part.get_end_point());
    }
    for point in points {
        let coarse = rounded_point(&point, 2.0);
        let fine = rounded_point(&point, 256.0);
        if let Some(previous) = junctions.insert(coarse, fine)
            && previous != fine
        {
            return true;
        }
    }
    false
}

pub(super) fn normalize_edges_pub(shapes: &mut [Vec<BezierEdge>]) {
    for shape in shapes.iter_mut() {
        let mut normalized: Vec<BezierEdge> = Vec::new();
        for edge in shape.iter() {
            if edge.is_empty() {
                continue;
            }
            if edge.points.len() == 3 {
                let start = edge.points[0];
                let control = edge.points[1];
                let end = edge.points[2];
                let dx = control.x - start.x;
                let dy = control.y - start.y;
                let ex = end.x - start.x;
                let ey = end.y - start.y;
                if dx * ey - dy * ex == 0.0 {
                    let denominator = if dx == 0.0 {
                        2.0 * dy - ey
                    } else {
                        2.0 * dx - ex
                    };
                    let t = if denominator == 0.0 {
                        0.0
                    } else if dx != 0.0 {
                        dx / denominator
                    } else {
                        dy / denominator
                    };
                    if t > 0.0 && t < 1.0 {
                        // Collinear quadratic doubling back at its extremum.
                        let u = 1.0 - t;
                        let x = u * u * start.x + 2.0 * u * t * control.x + t * t * end.x;
                        let y = u * u * start.y + 2.0 * u * t * control.y + t * t * end.y;
                        normalized.push(BezierEdge::line(start.x, start.y, x, y));
                        normalized.push(BezierEdge::line(x, y, end.x, end.y));
                        continue;
                    }
                }
            }
            let mut shrunk = edge.clone();
            shrunk.shrink_to_line();
            normalized.push(shrunk);
        }
        *shape = normalized;
    }
}

/// Overlap detection entry (Java
/// `detectOverlappingEdges`).
pub(super) fn detect_overlapping_edges(
    shapes: &mut [Vec<BezierEdge>],
    fill_styles0: &[i32],
    fill_styles1: &[i32],
    layers: &[i32],
    was_small: bool,
) {
    let mut all_bew: Vec<Rc<Bew>> = Vec::new();
    for (i1, shape) in shapes.iter().enumerate() {
        for (j1, be) in shape.iter().enumerate() {
            all_bew.push(Rc::new(Bew {
                edge: be.clone(),
                layer: layers[i1],
                shape_index: i1,
                edge_index: j1,
            }));
        }
    }
    let mut strokes: Vec<Rc<Bew>> = Vec::new();
    let mut fills: Vec<Rc<Bew>> = Vec::new();
    for bew in &all_bew {
        if fill_styles0[bew.shape_index] == 0 && fill_styles1[bew.shape_index] == 0 {
            strokes.push(Rc::clone(bew));
        } else {
            fills.push(Rc::clone(bew));
        }
    }
    handle_bew_list(&strokes, shapes, was_small);
    handle_bew_list(&fills, shapes, was_small);
    normalize_edges_pub(shapes);
}
