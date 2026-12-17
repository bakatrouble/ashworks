// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `MorphShapeEndings` (Java
//! `MorphShapeEndings.java:91-339`, FLEX-219
//! L511): recovers visible morph endpoints
//! that a compiler emitted as ordinary
//! (possibly merged) shapes by matching the
//! shape's per-group paints against each
//! candidate morph's ratio-65535 endpoint
//! paints, then rewriting the timeline tag
//! list (endpoint `EndPlacement`s in, the
//! compiled shape placement out, source
//! display list restored next frame).
//!
//! Deviations (documented): Java strokes
//! line paths (`BasicStroke(1)`) and the
//! paint-difference tolerance (`BasicStroke(2)`
//! subtract) via AWT; the port has no
//! stroke-to-path geometry, so line-paint
//! areas are the unstroked path areas (open
//! strokes drop out of both sides equally)
//! and paint equality requires an empty
//! area XOR with no tolerance — a compiler
//! split/rejoined quadratic simply does not
//! restore (conservative). Fill/line path
//! export reuses the shared
//! `build_shape_export_data` seam via
//! `shape_paints::export_style_segments`
//! (Java `PathExporter` statics). Style
//! normalization follows Java
//! `normalizedFill` shape-4 form except the
//! RGB->RGBA widening the type port already
//! flattens.

pub mod paints;
pub mod place;

use std::collections::{BTreeMap, HashSet};

use crate::flash::swf::Swf;
use crate::flash::tags::place_object2_tag::PlaceObject2Tag;
use crate::flash::tags::remove_object2_tag::RemoveObject2Tag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::matrix::Matrix;

use super::morph_shape_symbols::MorphShapeSymbols;
use paints::{
    PaintCaches, endpoint_paints, is_morph_tag, is_shape_tag, same_paints, target_paints,
};
use place::{ColorKind, place_view, remove_depth};

/// Normalized-fixed endpoint ratio (Java
/// `EndPlacement` `ratio = 65535`).
const END_RATIO: i32 = 65535;

/// Per-depth display state (Java `State`).
#[derive(Debug, Clone)]
struct State {
    depth: i32,
    character_id: i32,
    matrix: Matrix,
    color: Option<ColorKind>,
    neutral: bool,
    placement_idx: Option<usize>,
}

impl State {
    fn new(depth: i32) -> Self {
        Self {
            depth,
            character_id: -1,
            matrix: Matrix::default(),
            color: None,
            neutral: true,
            placement_idx: None,
        }
    }

    /// Java `neutral(state)`: accumulated flag
    /// plus identity color transform.
    fn is_neutral(&self) -> bool {
        self.neutral && self.color.as_ref().is_none_or(ColorKind::is_identity)
    }
}

/// Restore morph endings over a timeline tag
/// list (Java `restore`, :91-233). Returns a
/// new tag list; untampered tags pass through
/// in order.
#[must_use]
pub fn restore(swf: &Swf, tags: &[ResolvedTag], symbols: &MorphShapeSymbols) -> Vec<ResolvedTag> {
    let mut caches = PaintCaches::default();
    let mut previous: BTreeMap<i32, State> = BTreeMap::new();
    let mut current: BTreeMap<i32, State> = BTreeMap::new();
    let mut result: Vec<ResolvedTag> = Vec::new();
    let mut frame: Vec<(usize, ResolvedTag)> = Vec::new();
    let mut restores: Vec<ResolvedTag> = Vec::new();
    for (idx, tag) in tags.iter().enumerate() {
        if let Some(view) = place_view(tag) {
            // Java: fresh state when absent or
            // the placement is not a move.
            if !view.is_move {
                current.insert(view.depth, State::new(view.depth));
            }
            let state = current
                .entry(view.depth)
                .or_insert_with(|| State::new(view.depth));
            if view.character_id >= 0 {
                state.character_id = view.character_id;
            }
            if let Some(matrix) = &view.matrix {
                state.matrix = matrix.clone();
            }
            state.color.clone_from(&view.color);
            state.neutral &= view.neutral;
            state.placement_idx = Some(idx);
        } else if let Some(depth) = remove_depth(tag) {
            current.remove(&depth);
        }
        frame.push((idx, tag.clone()));
        if !matches!(tag, ResolvedTag::ShowFrame(_)) {
            continue;
        }
        result.append(&mut restores);
        let (mut endings, replaced, new_restores) =
            process_frame(swf, &frame, &current, &previous, symbols, &mut caches);
        restores = new_restores;
        for (pos, (_, frame_tag)) in frame.iter().enumerate() {
            if matches!(frame_tag, ResolvedTag::ShowFrame(_)) {
                result.append(&mut endings);
            }
            if !replaced.contains(&pos) {
                result.push(frame_tag.clone());
            }
        }
        previous = current
            .values()
            .map(|state| (state.depth, state.clone()))
            .collect();
        frame.clear();
    }
    if frame.iter().any(|(_, tag)| place_view(tag).is_some()) {
        result.append(&mut restores);
    }
    result.extend(frame.into_iter().map(|(_, tag)| tag));
    result
}

/// Synthetic endpoint placement (Java
/// `EndPlacement` constructor).
fn end_placement(state: &State) -> ResolvedTag {
    let mut place = PlaceObject2Tag::new();
    place.depth = state.depth;
    place.character_id = state.character_id;
    place.place_flag_has_character = true;
    place.place_flag_has_matrix = true;
    place.matrix = Some(state.matrix.clone());
    place.place_flag_has_ratio = true;
    place.ratio = END_RATIO;
    ResolvedTag::PlaceObject2(place)
}

/// Next-frame restore placement (Java
/// `PlaceObject2Tag` restore block).
fn restore_placement(state: &State) -> ResolvedTag {
    let mut place = PlaceObject2Tag::new();
    place.depth = state.depth;
    place.character_id = state.character_id;
    place.place_flag_has_character = true;
    place.place_flag_has_matrix = true;
    place.matrix = Some(state.matrix.clone());
    ResolvedTag::PlaceObject2(place)
}

fn remove_tag(depth: i32) -> ResolvedTag {
    let mut remove = RemoveObject2Tag::new();
    remove.depth = depth;
    ResolvedTag::RemoveObject2(remove)
}

/// Process one frame's placements at its
/// ShowFrame (Java restore loop,
/// MorphShapeEndings.java:137-213). Returns
/// `(endings, replaced frame positions,
/// restores for the following frame)`.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java restore frame state"
)]
fn process_frame(
    swf: &Swf,
    frame: &[(usize, ResolvedTag)],
    current: &BTreeMap<i32, State>,
    previous: &BTreeMap<i32, State>,
    symbols: &MorphShapeSymbols,
    caches: &mut PaintCaches,
) -> (Vec<ResolvedTag>, HashSet<usize>, Vec<ResolvedTag>) {
    let mut endings: Vec<ResolvedTag> = Vec::new();
    let mut replaced: HashSet<usize> = HashSet::new();
    let mut restores: Vec<ResolvedTag> = Vec::new();
    let mut used: HashSet<i32> = HashSet::new();
    for (pos, tag) in frame.iter().enumerate() {
        let global_idx = tag.0;
        let Some(view) = place_view(&tag.1) else {
            continue;
        };
        let Some(end) = current.get(&view.depth) else {
            continue;
        };
        if end.placement_idx != Some(global_idx) || end.character_id < 0 || !end.is_neutral() {
            continue;
        }
        let Some(shape_tag) = swf.get_character(end.character_id) else {
            continue;
        };
        if !is_shape_tag(shape_tag) {
            continue;
        }
        let shape_id = end.character_id;
        let candidates: Vec<State> = previous
            .values()
            .filter(|candidate| {
                candidate.character_id >= 0
                    && swf
                        .get_character(candidate.character_id)
                        .is_some_and(is_morph_tag)
                    && !symbols.contains(candidate.character_id)
                    && candidate.is_neutral()
                    && candidate.matrix == end.matrix
                    && !used.contains(&candidate.depth)
                    && (current.get(&candidate.depth).is_none() || candidate.depth == view.depth)
            })
            .cloned()
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let targets = target_paints(caches, swf, shape_id);
        let mut matched: Vec<State> = Vec::new();
        let mut complete = true;
        'targets: for target in &targets {
            if target.is_empty() {
                continue;
            }
            let mut found: Option<State> = None;
            for candidate in &candidates {
                if matched.iter().any(|m| m.depth == candidate.depth) {
                    continue;
                }
                let endpoint = endpoint_paints(caches, swf, candidate.character_id);
                if same_paints(target, &endpoint) {
                    if found.is_some() {
                        // Ambiguous identical endpoints: retain
                        // the ordinary shape (Java sets match
                        // null and breaks the inner loop).
                        complete = false;
                        break 'targets;
                    }
                    found = Some(candidate.clone());
                }
            }
            if let Some(state) = found {
                matched.push(state);
            } else {
                complete = false;
                break;
            }
        }
        if !complete || matched.is_empty() {
            continue;
        }
        replaced.insert(pos);
        for state in &matched {
            endings.push(end_placement(state));
            used.insert(state.depth);
            restores.push(remove_tag(state.depth));
        }
        restores.push(restore_placement(end));
    }
    (endings, replaced, restores)
}
