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

use super::morph_shape_fixer_holes::{ClosedBatch, collect_closed_batches};

fn is_empty_path(path: &[BezierEdge]) -> bool {
    path.iter().all(BezierEdge::is_empty)
}

/// Read-only inputs of [`merge_similar`].
pub(super) struct MergeSimilarInputs<'a> {
    pub shape_num: i32,
    pub fill_styles0: &'a [i32],
    pub line_styles: &'a [i32],
    pub layers: &'a [i32],
    pub base_fill_styles: &'a FillStyleArray,
    pub base_line_styles: &'a LineStyleArray,
    pub fill_style_layers: &'a [Option<FillStyleArray>],
    pub line_style_layers: &'a [Option<LineStyleArray>],
}

/// Mutable outputs of [`merge_similar`].
pub(super) struct MergeSimilarOutputs<'a> {
    pub shapes: &'a mut [Vec<BezierEdge>],
}

/// Merges similar closed paths (Java
/// `mergeSimilar`; `Distances` threshold 10).
pub(super) fn merge_similar(
    inputs: &MergeSimilarInputs<'_>,
    outputs: &mut MergeSimilarOutputs<'_>,
) {
    let (closed_shapes, closed_fill, closed_line, closed_layers) = collect_closed_batches(
        &*outputs.shapes,
        inputs.fill_styles0,
        inputs.line_styles,
        inputs.layers,
    );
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
            if !merge_pair_compatible(
                inputs,
                &closed_fill,
                &closed_line,
                closed_layers[i1],
                i1,
                i2,
            ) {
                continue;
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

    dedup_replaced_edges(
        &closed_shapes,
        &closed_fill,
        &closed_line,
        &mut replacements,
        &mut removed_shapes,
    );

    apply_merge_replacements(
        outputs.shapes,
        &closed_shapes,
        &replacements,
        &removed_shapes,
    );
}

/// Replacement dedup sweep of [`merge_similar`].
fn dedup_replaced_edges(
    closed_shapes: &[ClosedBatch],
    closed_fill: &[i32],
    closed_line: &[i32],
    replacements: &mut HashMap<usize, usize>,
    removed_shapes: &mut HashSet<usize>,
) {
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
}

/// Replacement application of [`merge_similar`].
fn apply_merge_replacements(
    shapes: &mut [Vec<BezierEdge>],
    closed_shapes: &[ClosedBatch],
    replacements: &HashMap<usize, usize>,
    removed_shapes: &HashSet<usize>,
) {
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

/// Fill/line style compatibility of one shape pair
/// in [`merge_similar`].
fn merge_pair_compatible(
    inputs: &MergeSimilarInputs<'_>,
    closed_fill: &[i32],
    closed_line: &[i32],
    closed_layer: i32,
    i1: usize,
    i2: usize,
) -> bool {
    if closed_fill[i1] > 0 && closed_fill[i2] > 0 && closed_fill[i1] != closed_fill[i2] {
        let fa = fill_array_for(
            closed_layer,
            inputs.base_fill_styles,
            inputs.fill_style_layers,
        );
        let Some(fa) = fa else { return false };
        let fs1 = fa
            .fill_styles
            .get(usize::try_from(closed_fill[i1] - 1).unwrap_or(usize::MAX));
        let fs2 = fa
            .fill_styles
            .get(usize::try_from(closed_fill[i2] - 1).unwrap_or(usize::MAX));
        match (fs1, fs2) {
            (Some(a), Some(b)) => {
                if a != b {
                    return false;
                }
            }
            _ => return false,
        }
    }
    if closed_line[i1] > 0 && closed_line[i2] > 0 && closed_line[i1] != closed_line[i2] {
        let lsa = line_array_for(
            closed_layer,
            inputs.base_line_styles,
            inputs.line_style_layers,
        );
        let Some(lsa) = lsa else { return false };
        let equal = if inputs.shape_num <= 3 {
            let LineStyleArray::V1(list) = lsa else {
                return false;
            };
            let ls1 = list.get(usize::try_from(closed_line[i1] - 1).unwrap_or(usize::MAX));
            let ls2 = list.get(usize::try_from(closed_line[i2] - 1).unwrap_or(usize::MAX));
            matches!((ls1, ls2), (Some(a), Some(b)) if a == b)
        } else {
            let LineStyleArray::V2(list) = lsa else {
                return false;
            };
            let ls1 = list.get(usize::try_from(closed_line[i1] - 1).unwrap_or(usize::MAX));
            let ls2 = list.get(usize::try_from(closed_line[i2] - 1).unwrap_or(usize::MAX));
            matches!((ls1, ls2), (Some(a), Some(b)) if a == b)
        };
        if !equal {
            return false;
        }
    }
    true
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
