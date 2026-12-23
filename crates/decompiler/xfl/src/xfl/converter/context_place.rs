// SPDX-License-Identifier: LGPL-3.0-or-later
//! Place-usage recording for XFL export (split of
//! `context_usages`): the `usage_place` walk step and
//! its flag bits.

use std::collections::BTreeMap;

/// Place-usage flag bits (move/name/color/cache/matrix).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceFlags(u8);

impl PlaceFlags {
    pub const MOVE: Self = Self(1 << 0);
    pub const NAME: Self = Self(1 << 1);
    pub const COLOR: Self = Self(1 << 2);
    pub const CACHE_BITMAP: Self = Self(1 << 3);
    pub const MATRIX: Self = Self(1 << 4);

    #[must_use]
    pub const fn bit(on: bool, flag: Self) -> Self {
        if on { flag } else { Self(0) }
    }

    fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for PlaceFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Read-only inputs of [`usage_place`].
pub(super) struct UsagePlaceInputs {
    pub depth: i32,
    pub flags: PlaceFlags,
    pub character_id: i32,
}

/// Mutable outputs of [`usage_place`].
pub(super) struct UsagePlaceOutputs<'a> {
    pub depth_map: &'a mut BTreeMap<i32, i32>,
    pub depth_name: &'a mut BTreeMap<i32, bool>,
    pub depth_color: &'a mut BTreeMap<i32, bool>,
    pub depth_cache: &'a mut BTreeMap<i32, bool>,
    pub depth_matrix: &'a mut BTreeMap<i32, bool>,
    pub usages: &'a mut BTreeMap<i32, i64>,
}

pub(super) fn usage_place(inputs: &UsagePlaceInputs, outputs: &mut UsagePlaceOutputs<'_>) {
    let depth = inputs.depth;
    let flags = inputs.flags;
    let character_id = inputs.character_id;
    let depth_map = &mut *outputs.depth_map;
    let depth_name = &mut *outputs.depth_name;
    let depth_color = &mut *outputs.depth_color;
    let depth_cache = &mut *outputs.depth_cache;
    let depth_matrix = &mut *outputs.depth_matrix;
    let usages = &mut *outputs.usages;
    let flag_move = flags.contains(PlaceFlags::MOVE);
    let has_name = flags.contains(PlaceFlags::NAME);
    let has_color = flags.contains(PlaceFlags::COLOR);
    let cache_bitmap = flags.contains(PlaceFlags::CACHE_BITMAP);
    let has_matrix = flags.contains(PlaceFlags::MATRIX);
    if flag_move == depth_map.contains_key(&depth) {
        if !flag_move {
            depth_name.insert(depth, false);
            depth_color.insert(depth, false);
            depth_cache.insert(depth, false);
            depth_matrix.insert(depth, false);
        }
        if has_name {
            depth_name.insert(depth, true);
        } else if has_color {
            depth_color.insert(depth, true);
        } else if cache_bitmap {
            depth_cache.insert(depth, true);
        } else if has_matrix {
            depth_matrix.insert(depth, true);
        }
        let mut ch = character_id;
        if ch == -1 {
            if let Some(known) = depth_map.get(&depth) {
                ch = *known;
            }
        } else {
            depth_map.insert(depth, ch);
        }
        if ch == -1 {
            return;
        }
        let count = usages.entry(ch).or_insert(0);
        *count += 1;
        // Java else-if chain: at most one bonus.
        if depth_name.get(&depth).copied().unwrap_or(false)
            || depth_color.get(&depth).copied().unwrap_or(false)
            || depth_cache.get(&depth).copied().unwrap_or(false)
            || depth_matrix.get(&depth).copied().unwrap_or(false)
        {
            *count += 1;
        }
    }
}
