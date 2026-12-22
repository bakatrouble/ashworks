// SPDX-License-Identifier: LGPL-3.0-or-later
//! `detectOverlappingEdgesOld` split from
//! `shape_fixer.rs` (Java `ShapeFixer` legacy
//! O(n^2) detector).
//!
//! Upstream the old detector is unreachable
//! (its only call site is commented out in
//! `detectOverlappingEdges`); it is ported
//! faithfully and exposed for parity testing.
//! `DEBUG_PRINT` output (always false upstream)
//! is dropped. Java `BezierPair` equality is
//! hash-code equality only, ported via the
//! wrapped `i32` pair hashes.

#![expect(
    clippy::float_cmp,
    reason = "intersection parameters are compared exactly against 0.0/1.0 by design"
)]
#![expect(
    clippy::cast_possible_wrap,
    reason = "int index arithmetic (j1--/j2--) mirrored with i64 indices"
)]

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;

use super::shape_fixer::ShapeFixer;

fn idx(i: i64) -> usize {
    usize::try_from(i).unwrap_or(0)
}

/// Shared borrowed state of the legacy detector
/// phases.
struct OldDetectCtx<'a> {
    shapes: &'a mut [Vec<BezierEdge>],
    fill_styles0: &'a [i32],
    fill_styles1: &'a [i32],
    line_styles: &'a [i32],
    layers: &'a [i32],
    splitted: &'a mut Vec<i32>,
}

/// Shape/edge index pair of one candidate comparison.
#[derive(Clone, Copy)]
struct PairIdx {
    i1: i64,
    i2: i64,
}

/// Intersection parameters collected for one pair.
#[derive(Default)]
struct Intersection {
    t1: Vec<f64>,
    t2: Vec<f64>,
    points: Vec<Point2d>,
}

/// Endpoint parameter test (exact 0.0/1.0).
fn is_endpoint(t: f64) -> bool {
    t == 0.0 || t == 1.0
}

/// Layer/style guards of the `i2` scan: `true` when
/// the shape pair is skipped.
fn pair_skipped(ctx: &OldDetectCtx, pair: PairIdx, layer: i32) -> bool {
    if ctx.layers[idx(pair.i2)] != layer {
        return true;
    }
    if ctx.fill_styles0[idx(pair.i1)] == 0
        && ctx.fill_styles1[idx(pair.i1)] == 0
        && (ctx.fill_styles0[idx(pair.i2)] != 0 || ctx.fill_styles1[idx(pair.i2)] != 0)
    {
        return true;
    }
    if ctx.fill_styles0[idx(pair.i2)] == 0
        && ctx.fill_styles1[idx(pair.i2)] == 0
        && (ctx.fill_styles0[idx(pair.i1)] != 0 || ctx.fill_styles1[idx(pair.i1)] != 0)
    {
        return true;
    }
    false
}

/// Intersection filtering: near-duplicate collapse,
/// endpoint-only rejection, first-pair ordering.
/// `false` when the pair is skipped.
fn filter_intersections(be1: &BezierEdge, be2: &BezierEdge, inter: &mut Intersection) -> bool {
    let shared_endpoint = be1.get_begin_point() == be2.get_begin_point()
        || be1.get_begin_point() == be2.get_end_point()
        || be1.get_end_point() == be2.get_begin_point()
        || be1.get_end_point() == be2.get_end_point();
    if shared_endpoint && inter.t1.len() == 1 {
        return false;
    }
    if inter.t1.len() > 1 {
        let eps = 1.0 / BezierEdge::ROUND_VALUE;
        let mut last = inter.points[0];
        let mut k: usize = 1;
        while k < inter.points.len() {
            let current = inter.points[k];
            if current.distance(&last) < eps {
                inter.points.remove(k);
                inter.t1.remove(k);
                inter.t2.remove(k);
                continue;
            }
            last = current;
            k += 1;
        }
    }
    if inter.t1.len() == 1 && is_endpoint(inter.t1[0]) && is_endpoint(inter.t2[0]) {
        return false;
    }
    if inter.t1.len() == 2
        && is_endpoint(inter.t1[0])
        && is_endpoint(inter.t1[1])
        && is_endpoint(inter.t2[0])
        && is_endpoint(inter.t2[1])
    {
        return false;
    }
    if inter.t1.len() == 2 && !(is_endpoint(inter.t1[0]) && is_endpoint(inter.t2[0])) {
        let first = inter.t1.remove(1);
        inter.t1.insert(0, first);
        let first2 = inter.t2.remove(1);
        inter.t2.insert(0, first2);
        let first_p = inter.points.remove(1);
        inter.points.insert(0, first_p);
    }
    true
}

/// Splits both edges at the chosen intersection,
/// reinserts the pieces, and adjusts `j1`/`j2`.
fn split_pair(
    ctx: &mut OldDetectCtx,
    be1: &BezierEdge,
    be2: &BezierEdge,
    inter: &Intersection,
    pair: PairIdx,
    j1: &mut i64,
    j2: &mut i64,
) {
    let split_point_index = usize::from(inter.points.len() > 1);
    ctx.splitted
        .push(be1.hash_code().wrapping_add(be2.hash_code()));
    let (mut be1_left, mut be1_right) = be1.split_at(inter.t1[split_point_index]);
    let (mut be2_left, mut be2_right) = be2.split_at(inter.t2[split_point_index]);
    let int_p = inter.points[split_point_index];
    be1_left.set_end_point(int_p);
    be1_right.set_begin_point(int_p);
    be2_left.set_end_point(int_p);
    be2_right.set_begin_point(int_p);
    be1_left.round_x();
    be1_right.round_x();
    be2_left.round_x();
    be2_right.round_x();
    if pair.i1 == pair.i2 {
        if *j1 < *j2 {
            ctx.shapes[idx(pair.i1)].remove(idx(*j2));
            ctx.shapes[idx(pair.i2)].remove(idx(*j1));
            *j2 -= 1;
        } else {
            ctx.shapes[idx(pair.i1)].remove(idx(*j1));
            ctx.shapes[idx(pair.i2)].remove(idx(*j2));
            *j1 -= 1;
        }
    } else {
        ctx.shapes[idx(pair.i1)].remove(idx(*j1));
        ctx.shapes[idx(pair.i2)].remove(idx(*j2));
    }
    let (mut n1, mut n2) = (*j1, *j2);
    if !be1_left.is_empty() {
        ctx.shapes[idx(pair.i1)].insert(idx(n1), be1_left);
        if pair.i1 == pair.i2 && n2 >= n1 {
            n2 += 1;
        }
        n1 += 1;
    }
    if !be1_right.is_empty() {
        ctx.shapes[idx(pair.i1)].insert(idx(n1), be1_right);
        if pair.i1 == pair.i2 && n2 >= n1 {
            n2 += 1;
        }
        // Java increments n1 here too (dead store).
    }
    if !be2_left.is_empty() {
        ctx.shapes[idx(pair.i2)].insert(idx(n2), be2_left);
        n2 += 1;
    }
    if !be2_right.is_empty() {
        ctx.shapes[idx(pair.i2)].insert(idx(n2), be2_right);
    }
    let _ = n2;
    *j1 -= 1;
}

/// One `j2` candidate comparison. Returns `true`
/// when the `j1` scan must restart.
fn pair_step(
    ctx: &mut OldDetectCtx,
    be1: &BezierEdge,
    pair: PairIdx,
    j1: &mut i64,
    j2: &mut i64,
) -> bool {
    let be2 = ctx.shapes[idx(pair.i2)][idx(*j2)].clone();
    if pair.i1 == pair.i2 && *j1 == *j2 {
        *j2 += 1;
        return false;
    }
    if be1.is_empty() {
        ctx.shapes[idx(pair.i1)].remove(idx(*j1));
        // Java decrements j2 here; it is reset by loopj1 restart.
        *j1 -= 1;
        return true;
    }
    if be2.is_empty() {
        ctx.shapes[idx(pair.i2)].remove(idx(*j2));
        if pair.i1 == pair.i2 && *j1 > *j2 {
            *j1 -= 1;
        }
        // Java: j2-- then loop update j2++ (net same index).
        return false;
    }
    if (be1 == &be2 || be1.equals_reverse(&be2))
        && ctx.line_styles[idx(pair.i1)] == ctx.line_styles[idx(pair.i2)]
    {
        ctx.shapes[idx(pair.i2)].remove(idx(*j2));
        if pair.i1 == pair.i2 && *j1 > *j2 {
            *j1 -= 1;
        }
        return false;
    }
    let pair_hash = be1.hash_code().wrapping_add(be2.hash_code());
    if ctx.splitted.contains(&pair_hash) {
        *j2 += 1;
        return false;
    }
    let mut inter = Intersection::default();
    if !be1.intersects(&be2, &mut inter.t1, &mut inter.t2, &mut inter.points) {
        *j2 += 1;
        return false;
    }
    if inter.t1.is_empty() {
        *j2 += 1;
        return false;
    }
    if !filter_intersections(be1, &be2, &mut inter) {
        *j2 += 1;
        return false;
    }
    split_pair(ctx, be1, &be2, &inter, pair, j1, j2);
    true
}

/// The `i2`/`j2` scan for one `j1` edge. Returns
/// `true` when the `j1` scan must restart.
fn scan_i2_pairs(ctx: &mut OldDetectCtx, i1: i64, j1: &mut i64) -> bool {
    let be1 = ctx.shapes[idx(i1)][idx(*j1)].clone();
    let layer = ctx.layers[idx(i1)];
    let mut i2: i64 = 0;
    while i2 < ctx.shapes.len() as i64 {
        let pair = PairIdx { i1, i2 };
        if pair_skipped(ctx, pair, layer) {
            i2 += 1;
            continue;
        }
        let mut j2: i64 = 0;
        while j2 < ctx.shapes[idx(i2)].len() as i64 {
            if pair_step(ctx, &be1, pair, j1, &mut j2) {
                return true;
            }
        }
        i2 += 1;
    }
    false
}

impl ShapeFixer {
    /// Legacy overlap detector (Java
    /// `detectOverlappingEdgesOld`).
    pub fn detect_overlapping_edges_old(
        shapes: &mut [Vec<BezierEdge>],
        fill_styles0: &[i32],
        fill_styles1: &[i32],
        line_styles: &[i32],
        layers: &[i32],
    ) {
        let mut splitted_pair_hashes: Vec<i32> = Vec::new();
        let mut ctx = OldDetectCtx {
            shapes,
            fill_styles0,
            fill_styles1,
            line_styles,
            layers,
            splitted: &mut splitted_pair_hashes,
        };
        let mut i1: i64 = 0;
        while i1 < ctx.shapes.len() as i64 {
            let mut j1: i64 = 0;
            while j1 < ctx.shapes[idx(i1)].len() as i64 {
                scan_i2_pairs(&mut ctx, i1, &mut j1);
                j1 += 1;
            }
            i1 += 1;
        }
        super::shape_fixer_sweep::normalize_edges_pub(ctx.shapes);
    }
}
