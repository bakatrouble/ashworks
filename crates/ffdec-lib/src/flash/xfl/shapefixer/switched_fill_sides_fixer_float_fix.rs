// SPDX-License-Identifier: LGPL-3.0-or-later
//! `fixSidesInLayer`/`fixSwitchedFills` split
//! from `switched_fill_sides_fixer_float.rs`
//! (Java `SwitchedFillSidesFixerFloat`).
//!
//! Preserved upstream quirks: the write-back
//! loop breaks after the first edge of each
//! shape (Java `break` at loop end), so only
//! the first edge's fill mapping is applied
//! per shape; `System.err`/FINE-log debug
//! output keyed to specific coordinates is
//! dropped.

use std::collections::HashMap;

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;

use super::switched_fill_sides_fixer_float::{
    EdgeFactory, SwitchedEdge, create_edge_map, create_path_from_edge_map,
};

fn map_put(map: &mut Vec<(BezierEdge, i64)>, key: BezierEdge, value: i64) {
    if let Some(entry) = map.iter_mut().find(|(k, _)| k == &key) {
        entry.1 = value;
    } else {
        map.push((key, value));
    }
}

fn map_get(map: &[(BezierEdge, i64)], key: &BezierEdge) -> Option<i64> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
}

fn group_lists_by_fill(edges: &[SwitchedEdge]) -> (Vec<Vec<SwitchedEdge>>, Vec<i64>) {
    let mut fill_style_idx: i64 = i64::MAX;
    let mut current_list: Vec<SwitchedEdge> = Vec::new();
    let mut all_lists: Vec<Vec<SwitchedEdge>> = Vec::new();
    let mut list_fills: Vec<i64> = Vec::new();
    for edge in edges {
        if fill_style_idx != edge.fill_style_idx {
            if fill_style_idx != i64::MAX {
                all_lists.push(std::mem::take(&mut current_list));
                list_fills.push(fill_style_idx);
            }
            fill_style_idx = edge.fill_style_idx;
        }
        current_list.push(edge.clone());
    }
    if !current_list.is_empty() {
        all_lists.push(current_list);
        list_fills.push(fill_style_idx);
    }
    (all_lists, list_fills)
}

#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java fixSidesInLayer signature"
)]
fn fix_sides_in_layer(
    factory: &mut EdgeFactory,
    shapes: &mut [Vec<BezierEdge>],
    fill_styles0: &mut [i64],
    fill_styles1: &mut [i64],
    from: usize,
    to: usize,
) {
    // LinkedHashSet<Point2D> insertion order.
    let mut id_to_point: Vec<Point2d> = Vec::new();
    for shape in shapes.iter().take(to).skip(from) {
        for be in shape {
            for p in &be.points {
                if !id_to_point.contains(p) {
                    id_to_point.push(*p);
                }
            }
        }
    }
    let mut point_to_id: HashMap<Point2d, i64> = HashMap::new();
    for (i, pt) in id_to_point.iter().enumerate() {
        #[allow(
            clippy::cast_possible_wrap,
            reason = "point count fits i64/i32 by construction"
        )]
        let id = i as i64;
        point_to_id.insert(*pt, id);
    }
    let current_fill_edge_map = create_edge_map(
        factory,
        shapes,
        fill_styles0,
        fill_styles1,
        from,
        to,
        &point_to_id,
    );
    let edges = create_path_from_edge_map(&current_fill_edge_map);

    let (all_lists, list_fills) = group_lists_by_fill(&edges);

    let mut be_to_fill_style0: Vec<(BezierEdge, i64)> = Vec::new();
    let mut be_to_fill_style1: Vec<(BezierEdge, i64)> = Vec::new();
    for (list_index, list) in all_lists.iter().enumerate() {
        let fill_style_idx = list_fills[list_index];
        let mut poly = 0.0;
        for edge in list {
            let mut from_p = id_to_point[usize::try_from(edge.from_id).unwrap_or(0)];
            if edge.control_id != -1 {
                let to_p = id_to_point[usize::try_from(edge.control_id).unwrap_or(0)];
                poly += from_p.x * to_p.y - to_p.x * from_p.y;
                from_p = to_p;
            }
            let to_p = id_to_point[usize::try_from(edge.to_id).unwrap_or(0)];
            poly += from_p.x * to_p.y - to_p.x * from_p.y;
        }
        let clockwise = poly > 0.0;
        for edge in list {
            let be = edge.to_bezier_edge(&id_to_point);
            let be_rev = be.reverse();
            if clockwise {
                map_put(&mut be_to_fill_style1, be.clone(), fill_style_idx);
                map_put(&mut be_to_fill_style0, be_rev, fill_style_idx);
            } else {
                map_put(&mut be_to_fill_style0, be.clone(), fill_style_idx);
                map_put(&mut be_to_fill_style1, be_rev, fill_style_idx);
            }
        }
    }

    // Java iterates shape edges but breaks after
    // the first, so only the first edge applies.
    for i in from..to {
        let Some(be) = shapes[i].first().cloned() else {
            continue;
        };
        if fill_styles0[i] == 0 && fill_styles1[i] == 0 {
            continue;
        }
        fill_styles0[i] = map_get(&be_to_fill_style0, &be).unwrap_or(0);
        fill_styles1[i] = map_get(&be_to_fill_style1, &be).unwrap_or(0);
    }
}

/// Fixes switched fill sides per contiguous
/// layer run (Java `fixSwitchedFills`).
pub fn fix_switched_fills(
    shapes: &mut [Vec<BezierEdge>],
    fill_styles0: &mut [i64],
    fill_styles1: &mut [i64],
    layers: &[i64],
) {
    let mut factory = EdgeFactory::default();
    let mut from = 0_usize;
    for i in 1..layers.len() {
        if layers[i] != layers[i - 1] {
            fix_sides_in_layer(&mut factory, shapes, fill_styles0, fill_styles1, from, i);
            from = i;
        }
    }
    if !layers.is_empty() {
        fix_sides_in_layer(
            &mut factory,
            shapes,
            fill_styles0,
            fill_styles1,
            from,
            layers.len(),
        );
    }
}
