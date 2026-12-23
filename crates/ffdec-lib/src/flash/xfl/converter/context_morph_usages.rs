// SPDX-License-Identifier: LGPL-3.0-or-later
//! Multi-usage morph-shape detection (Java
//! `XFLConverter` morph usage walk).

use std::collections::{BTreeMap, HashSet};

use crate::flash::tags::resolved_tag::ResolvedTag;

use super::character::character_id;
use crate::flash::types::matrix::Matrix;
use crate::numconv::exact_eq_f32;

/// Multi-usage morph shapes (Java
/// `getMultiUsageMorphShapes` +
/// `walkMorphShapeUsages`,
/// `XFLConverter.java:1334-1387`).
#[must_use]
pub fn multi_usage_morph_shapes(tags: &[ResolvedTag]) -> HashSet<i32> {
    let mut usages: BTreeMap<i32, i64> = BTreeMap::new();
    walk_morph_usages(tags, &mut usages);
    usages
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(id, _)| id)
        .collect()
}

fn walk_morph_usages(tags: &[ResolvedTag], usages: &mut BTreeMap<i32, i64>) {
    let mut depth_map: BTreeMap<i32, i32> = BTreeMap::new();
    for tag in tags {
        match tag {
            ResolvedTag::DefineSprite(sprite) => walk_morph_usages(&sprite.sub_tags, usages),
            ResolvedTag::RemoveObject(rem) => {
                depth_map.remove(&rem.depth);
            }
            ResolvedTag::RemoveObject2(rem) => {
                depth_map.remove(&rem.depth);
            }
            ResolvedTag::PlaceObject(po) => {
                morph_place(po.depth, false, po.character_id, -1, &mut depth_map, usages);
            }
            ResolvedTag::PlaceObject2(po) => {
                morph_place(
                    po.depth,
                    po.place_flag_move,
                    if po.place_flag_has_character {
                        po.character_id
                    } else {
                        -1
                    },
                    po.ratio,
                    &mut depth_map,
                    usages,
                );
            }
            ResolvedTag::PlaceObject3(po) => {
                morph_place(
                    po.depth,
                    po.place_flag_move,
                    if po.place_flag_has_character {
                        po.character_id
                    } else {
                        -1
                    },
                    po.ratio,
                    &mut depth_map,
                    usages,
                );
            }
            ResolvedTag::PlaceObject4(po) => {
                morph_place(
                    po.depth,
                    po.place_flag_move,
                    if po.place_flag_has_character {
                        po.character_id
                    } else {
                        -1
                    },
                    po.ratio,
                    &mut depth_map,
                    usages,
                );
            }
            _ => {}
        }
    }
}

fn morph_place(
    depth: i32,
    flag_move: bool,
    character_id: i32,
    ratio: i32,
    depth_map: &mut BTreeMap<i32, i32>,
    usages: &mut BTreeMap<i32, i64>,
) {
    if flag_move == depth_map.contains_key(&depth) {
        let mut ch = character_id;
        if ch == -1 {
            if let Some(known) = depth_map.get(&depth) {
                ch = *known;
            }
        } else {
            depth_map.insert(depth, ch);
        }
        if ch != -1 && ratio <= 0 {
            *usages.entry(ch).or_insert(0) += 1;
        }
    }
}

pub(super) fn insert_placed(ret: &mut HashSet<i32>, has_character: bool, character_id: i32) {
    if has_character {
        ret.insert(character_id);
    }
}

pub(super) fn matrix_nonempty(matrix: &Matrix) -> bool {
    matrix.translate_x != 0
        || matrix.translate_y != 0
        || (matrix.has_scale
            && (!exact_eq_f32(matrix.scale_x, 1.0) || !exact_eq_f32(matrix.scale_y, 1.0)))
        || (matrix.has_rotate
            && (!exact_eq_f32(matrix.rotate_skew0, 0.0) || !exact_eq_f32(matrix.rotate_skew1, 0.0)))
}

/// Character id referenced by a tag, when it
/// defines one (re-export for converter modules).
#[must_use]
pub fn tag_character_id(tag: &ResolvedTag) -> Option<i32> {
    character_id(tag)
}
