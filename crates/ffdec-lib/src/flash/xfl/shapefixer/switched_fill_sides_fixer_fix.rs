// SPDX-License-Identifier: LGPL-3.0-or-later
//! `fixSidesInLayer`/`fixSwitchedFills` split
//! from `switched_fill_sides_fixer.rs` (Java
//! `SwitchedFillSidesFixer`).
//!
//! The Java exporter pass runs on a throwaway
//! `SWF` with no-op draw callbacks and only
//! collects grouped fill paths; the port calls
//! the shared `build_shape_export_data` edge-map
//! builder directly (bitmap-fill image lookups
//! against the empty SWF are not modeled).
//! `System.err`/FINE-log debug output dropped.
//! The write-back loop breaks after the first
//! non-empty edge per shape, exactly as
//! upstream.

use crate::flash::exporters::shape::i_edge::IEdge;
use crate::flash::exporters::shape::shape_export_data::{ShapeInput, build_shape_export_data};
use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::switched_fill_sides_fixer::{Polygon, build_containment, iedge_to_bezier};
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;

fn list_put(map: &mut Vec<(BezierEdge, Vec<i32>)>, key: BezierEdge, value: i32) {
    if let Some((_, list)) = map.iter_mut().find(|(k, _)| k == &key) {
        list.push(value);
    } else {
        map.push((key, vec![value]));
    }
}

fn single_put(map: &mut Vec<(BezierEdge, i32)>, key: &BezierEdge, value: i32) {
    if let Some(entry) = map.iter_mut().find(|(k, _)| k == key) {
        entry.1 = value;
    } else {
        map.push((key.clone(), value));
    }
}

fn single_get(map: &[(BezierEdge, i32)], key: &BezierEdge) -> Option<i32> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
}

fn single_contains(map: &[(BezierEdge, i32)], key: &BezierEdge) -> bool {
    map.iter().any(|(k, _)| k == key)
}

/// Arguments for [`fix_sides_in_layer`].
struct FixSidesInLayerArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub fill_list: &'a1 [Vec<IEdge>],
    pub shapes: &'a2 mut [Vec<BezierEdge>],
    pub fill_styles0: &'a3 mut [i32],
    pub fill_styles1: &'a4 mut [i32],
    pub layer_in: i32,
    pub start_index: usize,
    pub end_index: usize,
    pub global_to_local: &'a5 FastHashMap<i32, i32>,
}

fn fix_sides_in_layer(args: FixSidesInLayerArgs<'_, '_, '_, '_, '_>) {
    let FixSidesInLayerArgs {
        fill_list,
        shapes,
        fill_styles0,
        fill_styles1,
        layer_in,
        start_index,
        end_index,
        global_to_local,
    } = args;
    let layer = layer_in + 1;
    if layer < 0 || usize::try_from(layer).unwrap_or(usize::MAX) >= fill_list.len() {
        // Java logs a warning and returns.
        return;
    }
    let layer_edges = &fill_list[usize::try_from(layer).unwrap_or(0)];
    let (all_lists, list_fills) = fix_sides_group_edges(layer_edges);

    let polygons = fix_sides_polygons(&all_lists, &list_fills);

    let beziers = fix_sides_beziers(&polygons, &list_fills, global_to_local);
    let mut be_to_fill0: Vec<(BezierEdge, i32)> = Vec::new();
    let mut be_to_fill1: Vec<(BezierEdge, i32)> = Vec::new();
    fix_sides_single_pass(&beziers.fill0_list, &mut be_to_fill0, &mut be_to_fill1);
    fix_sides_single_pass(&beziers.fill1_list, &mut be_to_fill1, &mut be_to_fill0);

    fix_sides_apply(
        shapes,
        fill_styles0,
        fill_styles1,
        start_index,
        end_index,
        &be_to_fill0,
        &be_to_fill1,
    );
}

/// Edge grouping phase of [`fix_sides_in_layer`].
fn fix_sides_group_edges(layer_edges: &[IEdge]) -> (Vec<Vec<IEdge>>, Vec<i32>) {
    let mut fill_style_idx = i32::MAX;
    let mut current_list: Vec<IEdge> = Vec::new();
    let mut all_lists: Vec<Vec<IEdge>> = Vec::new();
    let mut list_fills: Vec<i32> = Vec::new();
    let (mut last_to_x, mut last_to_y) = (i32::MAX, i32::MAX);
    let (mut last_move_to_x, mut last_move_to_y) = (i32::MAX, i32::MAX);
    for e in layer_edges {
        if e.fill_style_idx() != fill_style_idx
            || e.from_x() != last_to_x
            || e.from_y() != last_to_y
            || (e.from_x() == last_move_to_x && e.from_y() == last_move_to_y)
        {
            if fill_style_idx != i32::MAX {
                all_lists.push(std::mem::take(&mut current_list));
                list_fills.push(fill_style_idx);
            }
            fill_style_idx = e.fill_style_idx();
            last_move_to_x = e.from_x();
            last_move_to_y = e.from_y();
        }
        current_list.push(*e);
        last_to_x = e.to_x();
        last_to_y = e.to_y();
    }
    if !current_list.is_empty() {
        all_lists.push(current_list);
        list_fills.push(fill_style_idx);
    }
    (all_lists, list_fills)
}

/// Polygon/containment phase of [`fix_sides_in_layer`].
fn fix_sides_polygons(all_lists: &[Vec<IEdge>], list_fills: &[i32]) -> Vec<Polygon> {
    let mut polygons: Vec<Polygon> = Vec::new();
    for (i, list) in all_lists.iter().enumerate() {
        polygons.push(Polygon::new(list.clone(), list_fills[i]));
    }
    build_containment(&mut polygons);
    for poly_index in 0..polygons.len() {
        let children = polygons[poly_index].children.clone();
        for child in children {
            polygons[child].parent = Some(poly_index);
        }
    }
    for poly_index in 0..polygons.len() {
        let mut depth = 0_i32;
        let mut parent = polygons[poly_index].parent;
        while let Some(p) = parent {
            parent = polygons[p].parent;
            depth += 1;
        }
        polygons[poly_index].filled = depth % 2 == 0;
    }
    polygons
}

/// Bezier edge lists of [`fix_sides_in_layer`].
struct FixSidesBeziers {
    fill0_list: Vec<(BezierEdge, Vec<i32>)>,
    fill1_list: Vec<(BezierEdge, Vec<i32>)>,
}

/// Bezier classification phase of [`fix_sides_in_layer`].
fn fix_sides_beziers(
    polygons: &[Polygon],
    list_fills: &[i32],
    global_to_local: &FastHashMap<i32, i32>,
) -> FixSidesBeziers {
    let mut be_to_fill0_list: Vec<(BezierEdge, Vec<i32>)> = Vec::new();
    let mut be_to_fill1_list: Vec<(BezierEdge, Vec<i32>)> = Vec::new();
    for (i, polygon) in polygons.iter().enumerate() {
        let fill_idx = list_fills[i];
        let clockwise = !polygon.ccw;
        let local_fs = *global_to_local.get(&fill_idx).unwrap_or(&0);
        for e in &polygon.list {
            let be = iedge_to_bezier(e);
            let be_rev = be.reverse();
            if polygon.filled == clockwise {
                list_put(&mut be_to_fill1_list, be.clone(), local_fs);
                list_put(&mut be_to_fill0_list, be_rev, local_fs);
            } else {
                list_put(&mut be_to_fill0_list, be.clone(), local_fs);
                list_put(&mut be_to_fill1_list, be_rev, local_fs);
            }
        }
    }
    FixSidesBeziers {
        fill0_list: be_to_fill0_list,
        fill1_list: be_to_fill1_list,
    }
}

/// One single-fill dedup pass of [`fix_sides_in_layer`].
fn fix_sides_single_pass(
    keys: &[(BezierEdge, Vec<i32>)],
    main: &mut Vec<(BezierEdge, i32)>,
    other: &mut Vec<(BezierEdge, i32)>,
) {
    for (be, list) in keys {
        let fs = if list.len() == 1 { list[0] } else { -1 };
        if !single_contains(main, be) || single_get(main, be).unwrap_or(0) > 0 || fs == -1 {
            single_put(main, be, fs);
        }
        let rev = be.reverse();
        if !single_contains(other, &rev) || single_get(other, &rev).unwrap_or(0) > 0 || fs == -1 {
            single_put(other, &rev, fs);
        }
    }
}

/// Write-back phase of [`fix_sides_in_layer`].
fn fix_sides_apply(
    shapes: &[Vec<BezierEdge>],
    fill_styles0: &mut [i32],
    fill_styles1: &mut [i32],
    start_index: usize,
    end_index: usize,
    be_to_fill0: &[(BezierEdge, i32)],
    be_to_fill1: &[(BezierEdge, i32)],
) {
    for i in start_index..end_index {
        for be in shapes[i].clone() {
            if be.is_empty() {
                continue;
            }
            let fs0before = fill_styles0[i];
            let fs1before = fill_styles1[i];
            if fs0before == 0 && fs1before == 0 {
                break;
            }
            let mut fs0after = single_get(be_to_fill0, &be).unwrap_or(0);
            let mut fs1after = single_get(be_to_fill1, &be).unwrap_or(0);
            if fs0after == -1 || fs1after == -1 {
                break;
            }
            if fs0after == 0 && fs1after == fs1before {
                fs0after = fs0before;
            } else if fs1after == 0 && fs0after == fs0before {
                fs1after = fs1before;
            }
            fill_styles0[i] = fs0after;
            fill_styles1[i] = fs1after;
            break;
        }
    }
}

/// Global-to-local fill style map (Java
/// `fixSwitchedFills` prologue).
fn global_to_local_map(
    records: &[ShapeRecord],
    fill_styles: &FillStyleArray,
) -> FastHashMap<i32, i32> {
    let mut map: FastHashMap<i32, i32> = fast_hash_map();
    let mut last_fs: i32 = 0;
    map.insert(0, 0);
    for i in 0..fill_styles.fill_styles.len() {
        last_fs += 1;
        let local = i32::try_from(i).unwrap_or(i32::MAX) + 1;
        map.insert(last_fs, local);
    }
    for rec in records {
        if let ShapeRecord::StyleChange(scr) = rec
            && scr.state_new_styles
            && let Some(fa) = &scr.fill_styles
        {
            for i in 0..fa.fill_styles.len() {
                last_fs += 1;
                let local = i32::try_from(i).unwrap_or(i32::MAX) + 1;
                map.insert(last_fs, local);
            }
        }
    }
    map
}

/// Arguments for [`fix_switched_fills`].
pub struct FixSwitchedFillsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub shape_num: i32,
    pub records: &'a1 [ShapeRecord],
    pub fill_styles: &'a2 FillStyleArray,
    pub line_styles: &'a3 LineStyleArray,
    pub shapes: &'a4 mut [Vec<BezierEdge>],
    pub fill_styles0: &'a5 mut [i32],
    pub fill_styles1: &'a6 mut [i32],
    pub layers: &'a7 [i32],
}

/// Fixes switched fill sides (Java
/// `fixSwitchedFills`).
pub fn fix_switched_fills(args: FixSwitchedFillsArgs<'_, '_, '_, '_, '_, '_, '_>) {
    let FixSwitchedFillsArgs {
        shape_num,
        records,
        fill_styles,
        line_styles,
        shapes,
        fill_styles0,
        fill_styles1,
        layers,
    } = args;
    let shape = ShapeWithStyle {
        fill_styles: fill_styles.clone(),
        line_styles: line_styles.clone(),
        shape_records: records.to_vec(),
        ..ShapeWithStyle::default()
    };
    let export_data = build_shape_export_data(shape_num, ShapeInput::WithStyle(&shape));
    let fill_list = &export_data.fill_paths;
    let global_to_local = global_to_local_map(records, fill_styles);
    let mut from = 0_usize;
    for i in 1..layers.len() {
        if layers[i] != layers[i - 1] {
            fix_sides_in_layer(FixSidesInLayerArgs {
                fill_list,
                shapes,
                fill_styles0,
                fill_styles1,
                layer_in: layers[i - 1],
                start_index: from,
                end_index: i,
                global_to_local: &global_to_local,
            });
            from = i;
        }
    }
    if let Some(&last_layer) = layers.last() {
        fix_sides_in_layer(FixSidesInLayerArgs {
            fill_list,
            shapes,
            fill_styles0,
            fill_styles1,
            layer_in: last_layer,
            start_index: from,
            end_index: layers.len(),
            global_to_local: &global_to_local,
        });
    }
}
