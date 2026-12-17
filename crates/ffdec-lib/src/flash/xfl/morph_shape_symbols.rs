// SPDX-License-Identifier: LGPL-3.0-or-later
//! Library wrappers for reused morphs and
//! morphs with instance color effects (Java
//! `MorphShapeSymbols`, `MorphShapeSymbols.java:38-150`),
//! ported onto resolved tags. Wrapped morphs
//! convert as library movie-clip symbols with
//! one frame per visible ratio instead of
//! inline shape-tween poses.
//!
//! Deviation (documented): class-name
//! placements are not resolved during the scan
//! (Java resolves via `getCharacterByClass`);
//! character-id placements cover the port's
//! tag model. Color identity follows the
//! converted `InstanceColor` all-default test.

use std::collections::{BTreeMap, HashSet};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;

/// Per-morph ratio profile (Java `Profile`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MorphProfile {
    /// Distinct visible ratios in first-seen
    /// order with their frame indices.
    pub frames: Vec<(i32, usize)>,
    /// Whether the morph needs a wrapper
    /// (reused or color-affected).
    pub wrapped: bool,
}

/// Collected morph wrapper profiles (Java
/// `MorphShapeSymbols`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MorphShapeSymbols {
    profiles: BTreeMap<i32, MorphProfile>,
}

struct DepthState {
    character_id: i32,
    ratio: i32,
    colored: bool,
}

impl Default for DepthState {
    fn default() -> Self {
        Self {
            character_id: -1,
            ratio: 0,
            colored: false,
        }
    }
}

fn terms_identity(has_add: bool, has_mult: bool, mults: [i32; 4], adds: [i32; 4]) -> bool {
    let mult_ok = !has_mult || mults.iter().all(|m| *m == 256);
    let add_ok = !has_add || adds.iter().all(|a| *a == 0);
    mult_ok && add_ok
}

fn cxform_identity(cx: &CxformWithAlpha) -> bool {
    terms_identity(
        cx.has_add_terms,
        cx.has_mult_terms,
        [
            cx.red_mult_term,
            cx.green_mult_term,
            cx.blue_mult_term,
            cx.alpha_mult_term,
        ],
        [
            cx.red_add_term,
            cx.green_add_term,
            cx.blue_add_term,
            cx.alpha_add_term,
        ],
    )
}

struct PlaceInfo {
    depth: i32,
    is_move: bool,
    character_id: i32,
    ratio: i32,
    colored: bool,
}

fn place_info(tag: &ResolvedTag) -> Option<PlaceInfo> {
    match tag {
        ResolvedTag::PlaceObject(po) => Some(PlaceInfo {
            depth: po.depth,
            is_move: false,
            character_id: po.character_id,
            ratio: -1,
            colored: po.color_transform.as_ref().is_some_and(|cx| {
                !terms_identity(
                    cx.has_add_terms,
                    cx.has_mult_terms,
                    [cx.red_mult_term, cx.green_mult_term, cx.blue_mult_term, 256],
                    [cx.red_add_term, cx.green_add_term, cx.blue_add_term, 0],
                )
            }),
        }),
        ResolvedTag::PlaceObject2(po) => Some(PlaceInfo {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            ratio: if po.place_flag_has_ratio {
                po.ratio
            } else {
                -1
            },
            colored: po.place_flag_has_color_transform
                && po
                    .color_transform
                    .as_ref()
                    .is_some_and(|cx| !cxform_identity(cx)),
        }),
        ResolvedTag::PlaceObject3(po) => Some(PlaceInfo {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            ratio: if po.place_flag_has_ratio {
                po.ratio
            } else {
                -1
            },
            colored: po.place_flag_has_color_transform
                && po
                    .color_transform
                    .as_ref()
                    .is_some_and(|cx| !cxform_identity(cx)),
        }),
        ResolvedTag::PlaceObject4(po) => Some(PlaceInfo {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            ratio: if po.place_flag_has_ratio {
                po.ratio
            } else {
                -1
            },
            colored: po.place_flag_has_color_transform
                && po
                    .color_transform
                    .as_ref()
                    .is_some_and(|cx| !cxform_identity(cx)),
        }),
        _ => None,
    }
}

fn is_morph(swf: &Swf, character_id: i32) -> bool {
    swf.get_character(character_id).is_some_and(|tag| {
        matches!(
            tag,
            ResolvedTag::DefineMorphShape(_) | ResolvedTag::DefineMorphShape2(_)
        )
    })
}

impl MorphShapeSymbols {
    /// Collect wrapper profiles (Java
    /// `collect`): scan placements, keep morphs
    /// that are reused or non-neutrally colored.
    #[must_use]
    pub fn collect(swf: &Swf, tags: &[ResolvedTag], reused: &HashSet<i32>) -> Self {
        let mut profiles: BTreeMap<i32, MorphProfile> = BTreeMap::new();
        scan(swf, tags, &mut profiles);
        for (id, profile) in &mut profiles {
            profile.wrapped |= reused.contains(id);
        }
        profiles.retain(|_, profile| profile.wrapped);
        Self { profiles }
    }

    /// Whether the morph is wrapped (Java
    /// `contains`).
    #[must_use]
    pub fn contains(&self, character_id: i32) -> bool {
        self.profiles.contains_key(&character_id)
    }

    /// Frame index for a visible ratio (Java
    /// `frame`); negative ratios clamp to 0.
    #[must_use]
    pub fn frame(&self, character_id: i32, ratio: i32) -> Option<usize> {
        let profile = self.profiles.get(&character_id)?;
        let wanted = if ratio < 0 { 0 } else { ratio };
        profile
            .frames
            .iter()
            .find(|(r, _)| *r == wanted)
            .map(|(_, frame)| *frame)
    }

    /// Wrapped character ids in scan order.
    #[must_use]
    pub fn character_ids(&self) -> Vec<i32> {
        self.profiles.keys().copied().collect()
    }

    /// Profile for a wrapped morph.
    #[must_use]
    pub fn profile(&self, character_id: i32) -> Option<&MorphProfile> {
        self.profiles.get(&character_id)
    }
}

fn scan(swf: &Swf, tags: &[ResolvedTag], profiles: &mut BTreeMap<i32, MorphProfile>) {
    let mut depths: BTreeMap<i32, DepthState> = BTreeMap::new();
    let mut pending_placement = false;
    for tag in tags {
        if let ResolvedTag::DefineSprite(sprite) = tag {
            scan(swf, &sprite.sub_tags, profiles);
            pending_placement = false;
            continue;
        }
        if let Some(place) = place_info(tag) {
            let state = depths.entry(place.depth).or_default();
            if !place.is_move {
                *state = DepthState::default();
            }
            if place.character_id >= 0 {
                state.character_id = place.character_id;
            }
            if place.ratio >= 0 {
                state.ratio = place.ratio;
            }
            state.colored |= place.colored;
            pending_placement = true;
        } else if let Some(depth) = remove_depth(tag) {
            depths.remove(&depth);
        } else if matches!(tag, ResolvedTag::ShowFrame(_)) {
            record(swf, &depths, profiles);
            pending_placement = false;
        }
    }
    // The timeline converter also emits a frame
    // for trailing placements.
    if pending_placement && !tags.is_empty() {
        record(swf, &depths, profiles);
    }
}

fn remove_depth(tag: &ResolvedTag) -> Option<i32> {
    match tag {
        ResolvedTag::RemoveObject(t) => Some(t.depth),
        ResolvedTag::RemoveObject2(t) => Some(t.depth),
        _ => None,
    }
}

fn record(
    swf: &Swf,
    depths: &BTreeMap<i32, DepthState>,
    profiles: &mut BTreeMap<i32, MorphProfile>,
) {
    for state in depths.values() {
        if !is_morph(swf, state.character_id) {
            continue;
        }
        let profile = profiles
            .entry(state.character_id)
            .or_insert_with(|| MorphProfile {
                frames: Vec::new(),
                wrapped: false,
            });
        if !profile
            .frames
            .iter()
            .any(|(ratio, _)| *ratio == state.ratio)
        {
            let frame = profile.frames.len();
            profile.frames.push((state.ratio, frame));
        }
        profile.wrapped |= state.colored;
    }
}
