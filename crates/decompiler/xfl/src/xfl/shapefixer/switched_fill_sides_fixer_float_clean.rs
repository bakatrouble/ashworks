// SPDX-License-Identifier: LGPL-3.0-or-later
//! `cleanEdgeMap` split from
//! `switched_fill_sides_fixer_float.rs` (Java
//! `SwitchedFillSidesFixerFloat`).

use std::collections::HashMap;

use super::switched_fill_sides_fixer_float::{EdgeFactory, SwitchedEdge};

/// Reorders each style path into a head-to-tail
/// chain, reversing edges found only in the
/// reverse coord map (Java `cleanEdgeMap` with
/// `USE_REVERSE_LOOKUP = true`).
pub(super) fn clean_edge_map(
    factory: &mut EdgeFactory,
    edge_map: &mut HashMap<i64, Vec<SwitchedEdge>>,
) {
    let style_keys: Vec<i64> = edge_map.keys().copied().collect();
    for style_idx in style_keys {
        let Some(sub_path_owned) = edge_map.get(&style_idx).cloned() else {
            continue;
        };
        if sub_path_owned.is_empty() {
            continue;
        }
        let mut sub_path = sub_path_owned;
        let mut tmp_path: Vec<SwitchedEdge> = Vec::new();
        let mut coord_map = create_coord_map(&sub_path);
        let mut reverse_coord_map = create_reverse_coord_map(&sub_path);
        let mut prev_edge: Option<SwitchedEdge> = None;
        while !sub_path.is_empty() {
            let mut idx: usize = 0;
            while idx < sub_path.len() {
                let mut jumped = false;
                if let Some(prev) = &prev_edge {
                    let sub_edge = &sub_path[idx];
                    if prev.to_id != sub_edge.from_id {
                        if let Some(edge) = find_next(&coord_map, prev) {
                            idx = position_of(&sub_path, &edge);
                        } else if let Some(rev_edge) = find_next(&reverse_coord_map, prev) {
                            idx = position_of(&sub_path, &rev_edge);
                            let reversed = factory
                                .reverse_with_new_fill_style(&rev_edge, rev_edge.fill_style_idx);
                            update_in_map(&mut coord_map, &rev_edge, &reversed, true);
                            update_in_map(&mut reverse_coord_map, &rev_edge, &reversed, false);
                            sub_path[idx] = reversed;
                        } else {
                            idx = 0;
                            prev_edge = None;
                        }
                        jumped = true;
                    }
                }
                if jumped {
                    continue;
                }
                let edge = sub_path.remove(idx);
                tmp_path.push(edge.clone());
                remove_from_map(&mut coord_map, &edge, true);
                remove_from_map(&mut reverse_coord_map, &edge, false);
                prev_edge = Some(edge);
            }
        }
        edge_map.insert(style_idx, tmp_path);
    }
}

fn position_of(path: &[SwitchedEdge], edge: &SwitchedEdge) -> usize {
    path.iter().position(|e| e == edge).unwrap_or(0)
}

fn create_coord_map(path: &[SwitchedEdge]) -> HashMap<i64, Vec<SwitchedEdge>> {
    let mut coord_map: HashMap<i64, Vec<SwitchedEdge>> = HashMap::new();
    for edge in path {
        coord_map
            .entry(edge.from_id)
            .or_default()
            .push(edge.clone());
    }
    coord_map
}

fn create_reverse_coord_map(path: &[SwitchedEdge]) -> HashMap<i64, Vec<SwitchedEdge>> {
    let mut coord_map: HashMap<i64, Vec<SwitchedEdge>> = HashMap::new();
    for edge in path {
        coord_map.entry(edge.to_id).or_default().push(edge.clone());
    }
    coord_map
}

fn remove_from_map(map: &mut HashMap<i64, Vec<SwitchedEdge>>, edge: &SwitchedEdge, forward: bool) {
    let key = if forward { edge.from_id } else { edge.to_id };
    let Some(list) = map.get_mut(&key) else {
        return;
    };
    if list.len() == 1 {
        map.remove(&key);
    } else if let Some(pos) = list.iter().position(|e| e == edge) {
        list.remove(pos);
    }
}

fn find_next(map: &HashMap<i64, Vec<SwitchedEdge>>, edge: &SwitchedEdge) -> Option<SwitchedEdge> {
    map.get(&edge.to_id).and_then(|list| list.first().cloned())
}

fn update_in_map(
    map: &mut HashMap<i64, Vec<SwitchedEdge>>,
    edge: &SwitchedEdge,
    new_edge: &SwitchedEdge,
    forward: bool,
) {
    let old_key = if forward { edge.from_id } else { edge.to_id };
    let new_key = if forward {
        new_edge.from_id
    } else {
        new_edge.to_id
    };
    if let Some(list) = map.get_mut(&old_key) {
        list.retain(|e| e != edge);
    }
    map.entry(new_key).or_default().push(new_edge.clone());
}
