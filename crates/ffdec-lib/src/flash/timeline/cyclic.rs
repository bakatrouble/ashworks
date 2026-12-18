// SPDX-License-Identifier: LGPL-3.0-or-later
//! Cyclic sprite character ids (Java
//! `SWF.getCyclicCharacters` port: sprites
//! that transitively place themselves).
//!
//! FLEX-271 performance adaptation (result
//! identical): the scan used to clone every
//! sprite's `sub_tags` and re-walk with a fresh
//! `HashSet` visited per start sprite, and
//! `build_timeline` recomputed it on every call
//! (per symbol, inside the parallel conversion
//! pool). It now builds a placed-sprite
//! adjacency once (ids only, no tag clones) and
//! marks visited by generation stamp; callers
//! on hot paths use [`Swf::cyclic_characters_cached`]
//! so the whole-SWF scan runs once per `Swf`.
//! Split from `builder` for the layout gate.

use std::collections::{HashMap, HashSet};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::has_character_id::HasCharacterId;

/// Placed-sprite adjacency: sprite ids in
/// character order, their slot index map, and
/// per-sprite placed sprite ids (tag order,
/// duplicates kept, as the original scan did).
fn placed_sprite_adjacency(swf: &Swf) -> (Vec<i32>, HashMap<i32, usize>, Vec<Vec<i32>>) {
    let mut sprite_ids: Vec<i32> = Vec::new();
    let mut adjacency: Vec<Vec<i32>> = Vec::new();
    for id in swf.character_ids() {
        if matches!(swf.get_character(id), Some(ResolvedTag::DefineSprite(_))) {
            sprite_ids.push(id);
            adjacency.push(Vec::new());
        }
    }
    let index_of: HashMap<i32, usize> = sprite_ids
        .iter()
        .enumerate()
        .map(|(index, id)| (*id, index))
        .collect();
    for (slot, id) in sprite_ids.iter().enumerate() {
        let Some(ResolvedTag::DefineSprite(sprite)) = swf.get_character(*id) else {
            continue;
        };
        for tag in &sprite.sub_tags {
            let character_id = match tag {
                ResolvedTag::PlaceObject(po) => po.get_character_id(),
                ResolvedTag::PlaceObject2(po) => po.get_character_id(),
                ResolvedTag::PlaceObject3(po) => po.get_character_id(),
                ResolvedTag::PlaceObject4(po) => po.get_character_id(),
                _ => continue,
            };
            if index_of.contains_key(&character_id) {
                adjacency[slot].push(character_id);
            }
        }
    }
    (sprite_ids, index_of, adjacency)
}

/// Cyclic sprite character ids (see module doc).
#[must_use]
#[allow(
    clippy::cognitive_complexity,
    reason = "generation-stamped DFS mirrors the original per-start walk"
)]
pub fn cyclic_characters(swf: &Swf) -> HashSet<i32> {
    let (sprite_ids, index_of, adjacency) = placed_sprite_adjacency(swf);
    let mut cyclic: HashSet<i32> = HashSet::new();
    let mut visited_gen: Vec<u32> = vec![0; sprite_ids.len()];
    let mut generation: u32 = 0;
    let mut stack: Vec<usize> = Vec::new();
    for (start_slot, start_id) in sprite_ids.iter().enumerate() {
        generation = generation.wrapping_add(1).max(1);
        if generation == u32::MAX {
            visited_gen.fill(0);
            generation = 1;
        }
        stack.clear();
        for placed in &adjacency[start_slot] {
            if let Some(&pos) = index_of.get(placed) {
                stack.push(pos);
            }
        }
        while let Some(current_slot) = stack.pop() {
            if current_slot == start_slot {
                cyclic.insert(*start_id);
                break;
            }
            if visited_gen[current_slot] == generation {
                continue;
            }
            visited_gen[current_slot] = generation;
            for placed in &adjacency[current_slot] {
                if let Some(&pos) = index_of.get(placed) {
                    stack.push(pos);
                }
            }
        }
    }
    cyclic
}

impl Swf {
    /// Cached cyclic sprite ids (FLEX-271): the
    /// once-per-`Swf` scan shared by every
    /// `build_timeline` call, including pool
    /// workers converting symbols in parallel.
    #[must_use]
    pub(crate) fn cyclic_characters_cached(&self) -> &HashSet<i32> {
        self.cyclic_characters_once
            .get_or_init(|| cyclic_characters(self))
    }
}
