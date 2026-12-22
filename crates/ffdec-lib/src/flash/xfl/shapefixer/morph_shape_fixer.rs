// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.MorphShapeFixer`
//! (Java subclass of `ShapeFixer` overriding
//! `beforeHandle`; `mergeSimilar` and
//! `fixHolesAndAntiClockwise` split into
//! sibling files).

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::xfl::shapefixer::morph_shape_fixer_merge::MergeSimilarArgs;

use super::morph_shape_fixer_holes::fix_holes_and_anti_clockwise;
use super::morph_shape_fixer_merge::merge_similar;
use crate::flash::xfl::shapefixer::shape_fixer::ShapeFixerHook;

/// Morph shape fixer (Java `MorphShapeFixer`).
#[derive(Debug, Clone, Copy, Default)]
pub struct MorphShapeFixer;

impl MorphShapeFixer {
    /// Hook body (Java `beforeHandle` override,
    /// called from `ShapeFixer::fix` with the
    /// morph hook installed).
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub fn before_handle(
        shape_num: i32,
        shapes: &mut Vec<Vec<BezierEdge>>,
        fill_styles0: &mut Vec<i32>,
        fill_styles1: &mut Vec<i32>,
        line_styles: &mut Vec<i32>,
        layers: &mut Vec<i32>,
        base_fill_styles: &FillStyleArray,
        base_line_styles: &LineStyleArray,
        fill_style_layers: &[Option<FillStyleArray>],
        line_style_layers: &[Option<LineStyleArray>],
    ) {
        remove_empty_edges(shapes);
        merge_similar(MergeSimilarArgs {
            shape_num,
            shapes,
            fill_styles0,
            line_styles,
            layers,
            base_fill_styles,
            base_line_styles,
            fill_style_layers,
            line_style_layers,
        });
        merge_with_same_prefix(shapes, fill_styles0, fill_styles1, line_styles);
        clear_duplicate_paths_next_to_each_other(shapes, fill_styles0, line_styles);
        fix_holes_and_anti_clockwise(shapes, fill_styles0, fill_styles1, line_styles, layers);
        merge_same_paths_with_opposite_fillstyles(
            shapes,
            fill_styles0,
            fill_styles1,
            line_styles,
            layers,
        );
    }
}

fn remove_empty_edges(shapes: &mut [Vec<BezierEdge>]) {
    for list in shapes.iter_mut() {
        let mut j = 0_usize;
        while j < list.len() {
            if list[j].is_empty() {
                list.remove(j);
            } else {
                j += 1;
            }
        }
    }
}

fn merge_same_paths_with_opposite_fillstyles(
    shapes: &mut Vec<Vec<BezierEdge>>,
    fill_styles0: &mut Vec<i32>,
    fill_styles1: &mut Vec<i32>,
    line_styles: &mut Vec<i32>,
    layers: &mut Vec<i32>,
) {
    let mut i1 = 0_usize;
    while i1 < shapes.len() {
        let mut i2 = 0_usize;
        while i2 < shapes.len() {
            if i1 == i2 {
                i2 += 1;
                continue;
            }
            if layers[i1] != layers[i2] {
                i2 += 1;
                continue;
            }
            if line_styles[i1] != line_styles[i2] {
                i2 += 1;
                continue;
            }
            if shapes[i1] != shapes[i2] {
                i2 += 1;
                continue;
            }
            let mut do_remove = false;
            if fill_styles0[i1] != 0
                && fill_styles1[i1] == 0
                && fill_styles1[i2] != 0
                && fill_styles0[i2] == 0
            {
                fill_styles1[i1] = fill_styles1[i2];
                do_remove = true;
            } else if fill_styles1[i1] != 0
                && fill_styles0[i1] == 0
                && fill_styles0[i2] != 0
                && fill_styles1[i2] == 0
            {
                fill_styles0[i1] = fill_styles0[i2];
                do_remove = true;
            }
            if do_remove {
                shapes.remove(i2);
                fill_styles0.remove(i2);
                fill_styles1.remove(i2);
                line_styles.remove(i2);
                layers.remove(i2);
                // Java: i2-- in the for-update, then the loop
                // increment moves past the shifted element.
            } else {
                i2 += 1;
            }
        }
        i1 += 1;
    }
}

fn clear_duplicate_paths_next_to_each_other(
    shapes: &mut [Vec<BezierEdge>],
    fill_styles0: &[i32],
    line_styles: &[i32],
) {
    let mut prev_list: Option<Vec<BezierEdge>> = None;
    let mut prev_i: usize = usize::MAX;
    for i in 0..shapes.len() {
        if shapes[i].is_empty() {
            continue;
        }
        if let Some(prev) = &prev_list {
            let prev_idx = prev_i;
            if fill_styles0[i] == fill_styles0[prev_idx]
                && line_styles[i] == line_styles[prev_idx]
                && shapes[i] == *prev
            {
                shapes[prev_idx].clear();
            }
        }
        prev_i = i;
        prev_list = Some(shapes[i].clone());
    }
}

fn merge_with_same_prefix(
    shapes: &mut [Vec<BezierEdge>],
    fill_styles0: &[i32],
    fill_styles1: &[i32],
    line_styles: &[i32],
) {
    let mut prev_list: Option<Vec<BezierEdge>> = None;
    let mut prev_i: usize = usize::MAX;
    let mut i = 0_usize;
    while i < shapes.len() {
        if shapes[i].is_empty() {
            i += 1;
            continue;
        }
        let mut cleared_current = false;
        if let Some(prev) = &prev_list {
            // Java reads neighbors at i-1 (not prevI) here.
            let prev_fill0 = fill_styles0[i - 1];
            let prev_fill1 = fill_styles1[i - 1];
            let prev_line = line_styles[i - 1];
            let line_style = line_styles[i];
            let fill0 = fill_styles0[i];
            let fill1 = fill_styles1[i];
            if fill0 == 0
                && fill1 == 0
                && line_style != 0
                && line_style == prev_line
                && prev.len() >= shapes[i].len()
                && prev
                    .iter()
                    .zip(shapes[i].iter())
                    .take(shapes[i].len())
                    .all(|(a, b)| a == b)
            {
                shapes[i].clear();
                cleared_current = true;
            } else if prev_fill0 == 0
                && prev_fill1 == 0
                && prev_line != 0
                && line_style == prev_line
                && shapes[i].len() >= prev.len()
                && prev
                    .iter()
                    .zip(shapes[i].iter())
                    .take(prev.len())
                    .all(|(a, b)| a == b)
            {
                shapes[prev_i].clear();
            }
        }
        if cleared_current {
            // Java `continue` skips the prev update.
            i += 1;
            continue;
        }
        prev_i = i;
        prev_list = Some(shapes[i].clone());
        i += 1;
    }
}

impl ShapeFixerHook for MorphShapeFixer {
    fn before_handle(
        &self,
        shape_num: i32,
        shapes: &mut Vec<Vec<BezierEdge>>,
        fill_styles0: &mut Vec<i32>,
        fill_styles1: &mut Vec<i32>,
        line_styles: &mut Vec<i32>,
        layers: &mut Vec<i32>,
        base_fill_styles: &FillStyleArray,
        base_line_styles: &LineStyleArray,
        fill_style_layers: &mut Vec<Option<FillStyleArray>>,
        line_style_layers: &mut Vec<Option<LineStyleArray>>,
    ) {
        Self::before_handle(
            shape_num,
            shapes,
            fill_styles0,
            fill_styles1,
            line_styles,
            layers,
            base_fill_styles,
            base_line_styles,
            fill_style_layers,
            line_style_layers,
        );
    }
}
