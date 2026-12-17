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

#![allow(
    clippy::float_cmp,
    reason = "Java source compares intersection parameters exactly (== 0.0/1.0)"
)]
#![allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    reason = "Java int index arithmetic (j1--/j2--) mirrored with i64 indices"
)]
#![allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "single Java detectOverlappingEdgesOld body preserved"
)]

use crate::flash::math::bezier_edge::BezierEdge;

use super::shape_fixer::ShapeFixer;

fn idx(i: i64) -> usize {
    usize::try_from(i).unwrap_or(0)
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
        let mut i1: i64 = 0;
        while i1 < shapes.len() as i64 {
            let layer = layers[idx(i1)];
            let mut j1: i64 = 0;
            while j1 < shapes[idx(i1)].len() as i64 {
                let be1 = shapes[idx(i1)][idx(j1)].clone();
                let mut restart_j1 = false;
                let mut i2: i64 = 0;
                while i2 < shapes.len() as i64 && !restart_j1 {
                    if layers[idx(i2)] != layer {
                        i2 += 1;
                        continue;
                    }
                    if fill_styles0[idx(i1)] == 0
                        && fill_styles1[idx(i1)] == 0
                        && (fill_styles0[idx(i2)] != 0 || fill_styles1[idx(i2)] != 0)
                    {
                        i2 += 1;
                        continue;
                    }
                    if fill_styles0[idx(i2)] == 0
                        && fill_styles1[idx(i2)] == 0
                        && (fill_styles0[idx(i1)] != 0 || fill_styles1[idx(i1)] != 0)
                    {
                        i2 += 1;
                        continue;
                    }
                    let mut j2: i64 = 0;
                    while j2 < shapes[idx(i2)].len() as i64 {
                        let be2 = shapes[idx(i2)][idx(j2)].clone();
                        if i1 == i2 && j1 == j2 {
                            j2 += 1;
                            continue;
                        }
                        if be1.is_empty() {
                            shapes[idx(i1)].remove(idx(j1));
                            // Java decrements j2 here; it is reset by loopj1 restart.
                            j1 -= 1;
                            restart_j1 = true;
                            break;
                        }
                        if be2.is_empty() {
                            shapes[idx(i2)].remove(idx(j2));
                            if i1 == i2 && j1 > j2 {
                                j1 -= 1;
                            }
                            // Java: j2-- then loop update j2++ (net same index).
                            continue;
                        }
                        if (be1 == be2 || be1.equals_reverse(&be2))
                            && line_styles[idx(i1)] == line_styles[idx(i2)]
                        {
                            shapes[idx(i2)].remove(idx(j2));
                            if i1 == i2 && j1 > j2 {
                                j1 -= 1;
                            }
                            continue;
                        }
                        let pair_hash = be1.hash_code().wrapping_add(be2.hash_code());
                        if splitted_pair_hashes.contains(&pair_hash) {
                            j2 += 1;
                            continue;
                        }
                        let (mut t1_ref, mut t2_ref, mut int_points) =
                            (Vec::new(), Vec::new(), Vec::new());
                        if !be1.intersects(&be2, &mut t1_ref, &mut t2_ref, &mut int_points) {
                            j2 += 1;
                            continue;
                        }
                        if t1_ref.is_empty() {
                            j2 += 1;
                            continue;
                        }
                        let shared_endpoint = be1.get_begin_point() == be2.get_begin_point()
                            || be1.get_begin_point() == be2.get_end_point()
                            || be1.get_end_point() == be2.get_begin_point()
                            || be1.get_end_point() == be2.get_end_point();
                        if shared_endpoint && t1_ref.len() == 1 {
                            j2 += 1;
                            continue;
                        }
                        if t1_ref.len() > 1 {
                            let eps = 1.0 / BezierEdge::ROUND_VALUE;
                            let mut last = int_points[0];
                            let mut k: usize = 1;
                            while k < int_points.len() {
                                let current = int_points[k];
                                if current.distance(&last) < eps {
                                    int_points.remove(k);
                                    t1_ref.remove(k);
                                    t2_ref.remove(k);
                                    continue;
                                }
                                last = current;
                                k += 1;
                            }
                        }
                        if t1_ref.len() == 1
                            && (t1_ref[0] == 0.0 || t1_ref[0] == 1.0)
                            && (t2_ref[0] == 0.0 || t2_ref[0] == 1.0)
                        {
                            j2 += 1;
                            continue;
                        }
                        if t1_ref.len() == 2
                            && (t1_ref[0] == 0.0 || t1_ref[0] == 1.0)
                            && (t1_ref[1] == 0.0 || t1_ref[1] == 1.0)
                            && (t2_ref[0] == 0.0 || t2_ref[0] == 1.0)
                            && (t2_ref[1] == 0.0 || t2_ref[1] == 1.0)
                        {
                            j2 += 1;
                            continue;
                        }
                        if t1_ref.len() == 2
                            && !((t1_ref[0] == 0.0 || t1_ref[0] == 1.0)
                                && (t2_ref[0] == 0.0 || t2_ref[0] == 1.0))
                        {
                            let first = t1_ref.remove(1);
                            t1_ref.insert(0, first);
                            let first2 = t2_ref.remove(1);
                            t2_ref.insert(0, first2);
                            let first_p = int_points.remove(1);
                            int_points.insert(0, first_p);
                        }
                        let split_point_index = usize::from(int_points.len() > 1);
                        splitted_pair_hashes.push(pair_hash);
                        let (mut be1_left, mut be1_right) = be1.split_at(t1_ref[split_point_index]);
                        let (mut be2_left, mut be2_right) = be2.split_at(t2_ref[split_point_index]);
                        let int_p = int_points[split_point_index];
                        be1_left.set_end_point(int_p);
                        be1_right.set_begin_point(int_p);
                        be2_left.set_end_point(int_p);
                        be2_right.set_begin_point(int_p);
                        be1_left.round_x();
                        be1_right.round_x();
                        be2_left.round_x();
                        be2_right.round_x();
                        if i1 == i2 {
                            if j1 < j2 {
                                shapes[idx(i1)].remove(idx(j2));
                                shapes[idx(i2)].remove(idx(j1));
                                j2 -= 1;
                            } else {
                                shapes[idx(i1)].remove(idx(j1));
                                shapes[idx(i2)].remove(idx(j2));
                                j1 -= 1;
                            }
                        } else {
                            shapes[idx(i1)].remove(idx(j1));
                            shapes[idx(i2)].remove(idx(j2));
                        }
                        let (mut n1, mut n2) = (j1, j2);
                        if !be1_left.is_empty() {
                            shapes[idx(i1)].insert(idx(n1), be1_left);
                            if i1 == i2 && n2 >= n1 {
                                n2 += 1;
                            }
                            n1 += 1;
                        }
                        if !be1_right.is_empty() {
                            shapes[idx(i1)].insert(idx(n1), be1_right);
                            if i1 == i2 && n2 >= n1 {
                                n2 += 1;
                            }
                            // Java increments n1 here too (dead store).
                        }
                        if !be2_left.is_empty() {
                            shapes[idx(i2)].insert(idx(n2), be2_left);
                            n2 += 1;
                        }
                        if !be2_right.is_empty() {
                            shapes[idx(i2)].insert(idx(n2), be2_right);
                        }
                        let _ = n2;
                        j1 -= 1;
                        restart_j1 = true;
                        break;
                    }
                    i2 += 1;
                }
                j1 += 1;
            }
            i1 += 1;
        }
        super::shape_fixer_sweep::normalize_edges_pub(shapes);
    }
}
