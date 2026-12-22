// SPDX-License-Identifier: LGPL-3.0-or-later
//! `mergeSimilar` split from
//! `morph_shape_fixer.rs` (Java
//! `MorphShapeFixer.mergeSimilar`).
//!
//! Java array indexing into style arrays throws
//! `ArrayIndexOutOfBounds` on out-of-range
//! indices; the port skips such pairs instead
//! (documented guard — real tag data is in
//! range).

use std::collections::{HashMap, HashSet};

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::distances::Distances;
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;

use super::morph_shape_fixer_holes::collect_closed_batches;

fn is_empty_path(path: &[BezierEdge]) -> bool {
    path.iter().all(BezierEdge::is_empty)
}

/// Arguments for [`merge_similar`].
pub(super) struct MergeSimilarArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub shape_num: i32,
    pub shapes: &'a1 mut [Vec<BezierEdge>],
    pub fill_styles0: &'a2 [i32],
    pub line_styles: &'a3 [i32],
    pub layers: &'a4 [i32],
    pub base_fill_styles: &'a5 FillStyleArray,
    pub base_line_styles: &'a6 LineStyleArray,
    pub fill_style_layers: &'a7 [Option<FillStyleArray>],
    pub line_style_layers: &'a8 [Option<LineStyleArray>],
}

/// Merges similar closed paths (Java
/// `mergeSimilar`; `Distances` threshold 10).
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn merge_similar(args: MergeSimilarArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let MergeSimilarArgs {
        shape_num,
        shapes,
        fill_styles0,
        line_styles,
        layers,
        base_fill_styles,
        base_line_styles,
        fill_style_layers,
        line_style_layers,
    } = args;
    let (closed_shapes, closed_fill, closed_line, closed_layers) =
        collect_closed_batches(shapes, fill_styles0, line_styles, layers);
    let mut replacements: HashMap<usize, usize> = HashMap::new();
    let mut removed_shapes: HashSet<usize> = HashSet::new();

    for i1 in 0..closed_shapes.len() {
        if replacements.contains_key(&i1) {
            continue;
        }
        for i2 in 0..closed_shapes.len() {
            if i1 == i2 || replacements.contains_key(&i2) {
                continue;
            }
            if closed_layers[i1] != closed_layers[i2] {
                continue;
            }
            if closed_fill[i1] > 0 && closed_fill[i2] > 0 && closed_fill[i1] != closed_fill[i2] {
                let fa = fill_array_for(closed_layers[i1], base_fill_styles, fill_style_layers);
                let Some(fa) = fa else { continue };
                let fs1 = fa
                    .fill_styles
                    .get(usize::try_from(closed_fill[i1] - 1).unwrap_or(usize::MAX));
                let fs2 = fa
                    .fill_styles
                    .get(usize::try_from(closed_fill[i2] - 1).unwrap_or(usize::MAX));
                match (fs1, fs2) {
                    (Some(a), Some(b)) => {
                        if a != b {
                            continue;
                        }
                    }
                    _ => continue,
                }
            }
            if closed_line[i1] > 0 && closed_line[i2] > 0 && closed_line[i1] != closed_line[i2] {
                let lsa = line_array_for(closed_layers[i1], base_line_styles, line_style_layers);
                let Some(lsa) = lsa else { continue };
                let equal = if shape_num <= 3 {
                    let LineStyleArray::V1(list) = lsa else {
                        continue;
                    };
                    let ls1 = list.get(usize::try_from(closed_line[i1] - 1).unwrap_or(usize::MAX));
                    let ls2 = list.get(usize::try_from(closed_line[i2] - 1).unwrap_or(usize::MAX));
                    matches!((ls1, ls2), (Some(a), Some(b)) if a == b)
                } else {
                    let LineStyleArray::V2(list) = lsa else {
                        continue;
                    };
                    let ls1 = list.get(usize::try_from(closed_line[i1] - 1).unwrap_or(usize::MAX));
                    let ls2 = list.get(usize::try_from(closed_line[i2] - 1).unwrap_or(usize::MAX));
                    matches!((ls1, ls2), (Some(a), Some(b)) if a == b)
                };
                if !equal {
                    continue;
                }
            }
            if closed_shapes[i1].edges.len() <= 1 || closed_shapes[i2].edges.len() <= 1 {
                continue;
            }
            if closed_line[i1] > 0 && closed_line[i2] == 0 {
                continue;
            }
            if is_empty_path(&closed_shapes[i1].edges) || is_empty_path(&closed_shapes[i2].edges) {
                continue;
            }
            let dist =
                Distances::get_batch_distance(&closed_shapes[i1].edges, &closed_shapes[i2].edges);
            if dist <= 10.0 {
                replacements.insert(i2, i1);
                removed_shapes.insert(i2);
            }
        }
    }

    for i in 0..closed_shapes.len() {
        let rep_i = replacements.get(&i).copied().unwrap_or(i);
        let list_i = &closed_shapes[rep_i].edges;
        for j in (i + 1)..closed_shapes.len() {
            if removed_shapes.contains(&j) && !replacements.contains_key(&j) {
                continue;
            }
            let rep_j = replacements.get(&j).copied().unwrap_or(j);
            let list_j = &closed_shapes[rep_j].edges;
            if closed_fill[i] != closed_fill[j] || closed_line[i] != closed_line[j] {
                continue;
            }
            if list_i == list_j {
                replacements.remove(&j);
                removed_shapes.insert(j);
            }
        }
    }

    for i in (0..closed_shapes.len()).rev() {
        let batch = &closed_shapes[i];
        let to = batch.shape_j + batch.edges.len() - 1;
        let from = batch.shape_j;
        let list = &mut shapes[batch.shape_i];
        if removed_shapes.contains(&i) {
            for j in (from..=to).rev() {
                if j < list.len() {
                    list.remove(j);
                }
            }
        }
        if let Some(&rep) = replacements.get(&i) {
            let replacement_edges = closed_shapes[rep].edges.clone();
            let insert_at = from.min(list.len());
            for (offset, edge) in replacement_edges.into_iter().enumerate() {
                list.insert(insert_at + offset, edge);
            }
        }
        if !removed_shapes.contains(&i) {
            for j in (from..=to).rev() {
                if j < list.len() && list[j].is_empty() {
                    list.remove(j);
                }
            }
        }
    }
}

fn fill_array_for<'a>(
    layer: i32,
    base: &'a FillStyleArray,
    layers: &'a [Option<FillStyleArray>],
) -> Option<&'a FillStyleArray> {
    if layer == -1 {
        Some(base)
    } else {
        layers
            .get(usize::try_from(layer).ok()?)
            .and_then(|option| option.as_ref())
    }
}

fn line_array_for<'a>(
    layer: i32,
    base: &'a LineStyleArray,
    layers: &'a [Option<LineStyleArray>],
) -> Option<&'a LineStyleArray> {
    if layer == -1 {
        Some(base)
    } else {
        layers
            .get(usize::try_from(layer).ok()?)
            .and_then(|option| option.as_ref())
    }
}
