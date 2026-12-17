// SPDX-License-Identifier: LGPL-3.0-or-later
//! Edge-map joining helpers (Java `ShapeExporterBase`
//! private methods, `ShapeExporterBase.java:284-330,503-693`):
//! sub-path distribution by style index, coordinate maps,
//! reverse-edge lookup (`USE_REVERSE_LOOKUP` = true), and
//! sorted path assembly.

use std::collections::HashMap;

use super::i_edge::IEdge;

pub(crate) type EdgeMap = HashMap<i32, Vec<IEdge>>;

fn coord_key(x: i32, y: i32) -> i64 {
    // Java (((long) x) << 32) | (y & 0xffffffffL).
    (i64::from(x) << 32) | i64::from(y.cast_unsigned())
}

fn create_coord_map(path: &[IEdge]) -> HashMap<i64, Vec<IEdge>> {
    let mut map: HashMap<i64, Vec<IEdge>> = HashMap::new();
    for e in path {
        map.entry(coord_key(e.from_x(), e.from_y()))
            .or_default()
            .push(*e);
    }
    map
}

fn create_reverse_coord_map(path: &[IEdge]) -> HashMap<i64, Vec<IEdge>> {
    let mut map: HashMap<i64, Vec<IEdge>> = HashMap::new();
    for e in path {
        map.entry(coord_key(e.to_x(), e.to_y()))
            .or_default()
            .push(*e);
    }
    map
}

fn remove_from_map(map: &mut HashMap<i64, Vec<IEdge>>, key: i64, edge: &IEdge) {
    if let Some(list) = map.get_mut(&key) {
        if list.len() == 1 {
            map.remove(&key);
        } else if let Some(pos) = list.iter().position(|e| e == edge) {
            list.remove(pos);
        }
    }
}

// Java updateEdgeInCoordMap (ShapeExporterBase.java:646-658).
fn update_in_coord_map(
    map: &mut HashMap<i64, Vec<IEdge>>,
    edge: &IEdge,
    new_edge: &IEdge,
    from: bool,
) {
    let (old_key, new_key) = if from {
        (
            coord_key(edge.from_x(), edge.from_y()),
            coord_key(new_edge.from_x(), new_edge.from_y()),
        )
    } else {
        (
            coord_key(edge.to_x(), edge.to_y()),
            coord_key(new_edge.to_x(), new_edge.to_y()),
        )
    };
    if let Some(list) = map.get_mut(&old_key)
        && let Some(pos) = list.iter().position(|e| e == edge)
    {
        list.remove(pos);
    }
    map.entry(new_key).or_default().push(*new_edge);
}

/// Join sub-path edges end-to-end (Java `cleanEdgeMap`,
/// `ShapeExporterBase.java:520-585`, `USE_REVERSE_LOOKUP`
/// = true at line 50).
pub(crate) fn clean_edge_map(edge_map: &mut EdgeMap) {
    let keys: Vec<i32> = edge_map.keys().copied().collect();
    for style_idx in keys {
        let mut sub_path = match edge_map.get(&style_idx) {
            Some(p) if !p.is_empty() => p.clone(),
            _ => continue,
        };
        let mut coord_map = create_coord_map(&sub_path);
        let mut reverse_map = create_reverse_coord_map(&sub_path);
        let mut tmp_path: Vec<IEdge> = Vec::new();
        let mut prev_edge: Option<IEdge> = None;
        while !sub_path.is_empty() {
            let mut idx = 0usize;
            while idx < sub_path.len() {
                if let Some(prev) = prev_edge {
                    let candidate = sub_path[idx];
                    if prev.to_x() != candidate.from_x() || prev.to_y() != candidate.from_y() {
                        let key = coord_key(prev.to_x(), prev.to_y());
                        let next = coord_map.get(&key).and_then(|l| l.first().copied());
                        if let Some(edge) = next {
                            idx = sub_path.iter().position(|e| *e == edge).unwrap_or(0);
                        } else {
                            let rev_key = coord_key(prev.to_x(), prev.to_y());
                            let rev_edge =
                                reverse_map.get(&rev_key).and_then(|l| l.first().copied());
                            if let Some(rev) = rev_edge {
                                idx = sub_path.iter().position(|e| *e == rev).unwrap_or(0);
                                let r = rev.reverse_with_new_fill_style(rev.fill_style_idx());
                                update_in_coord_map(&mut coord_map, &rev, &r, true);
                                update_in_coord_map(&mut reverse_map, &rev, &r, false);
                                sub_path[idx] = r;
                            } else {
                                idx = 0;
                                prev_edge = None;
                            }
                        }
                        continue;
                    }
                }
                let edge = sub_path.remove(idx);
                tmp_path.push(edge);
                remove_from_map(
                    &mut coord_map,
                    coord_key(edge.from_x(), edge.from_y()),
                    &edge,
                );
                remove_from_map(&mut reverse_map, coord_key(edge.to_x(), edge.to_y()), &edge);
                prev_edge = Some(edge);
            }
        }
        edge_map.insert(style_idx, tmp_path);
    }
}

pub(crate) fn process_sub_path(
    sub_path: &[IEdge],
    line_style_idx: i32,
    fill_style_idx0: i32,
    fill_style_idx1: i32,
    fill_map: &mut EdgeMap,
    line_map: &mut EdgeMap,
) {
    if fill_style_idx0 != 0 {
        let path = fill_map.entry(fill_style_idx0).or_default();
        for e in sub_path.iter().rev() {
            path.push(e.reverse_with_new_fill_style(fill_style_idx0));
        }
    }
    if fill_style_idx1 != 0 {
        fill_map
            .entry(fill_style_idx1)
            .or_default()
            .extend_from_slice(sub_path);
    }
    if line_style_idx != 0 {
        line_map
            .entry(line_style_idx)
            .or_default()
            .extend_from_slice(sub_path);
    }
}

pub(crate) fn create_path_from_edge_map(edge_map: &EdgeMap) -> Vec<IEdge> {
    let mut keys: Vec<i32> = edge_map.keys().copied().collect();
    keys.sort_unstable();
    let mut path = Vec::new();
    for k in keys {
        path.extend_from_slice(&edge_map[&k]);
    }
    path
}
