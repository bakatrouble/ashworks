//! XFL mask-layer depth planning.
//!
//! Depths follow the bottom-up layer stack (doc order is
//! top-first): a mask group occupies a contiguous block at
//! its stack position — the mask shape first, then its
//! masked layers bottom-up consuming two depths per element
//! slot — with `clip_depth` set to the last masked depth + 2
//! and the clip depth itself left unused. Layers below the
//! group stay below it; layers above continue after the
//! clip slot. Element slots are assigned per layer in
//! bottom-up order (not by first-appearance frame), so a
//! layer whose first element lands on a later frame keeps
//! its stack position. Without mask layers this reduces to
//! the plain bottom-up sequential scan.

use crate::xfl_place::{MAX_NESTING_DEPTH, collect_slot_keys};
use ash_xfl::{Layer, LayerType};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

/// One flattened timeline layer with its document index (the
/// numbering `parentLayerIndex` refers to; folders and guide
/// layers consume indices but produce no entry).
pub(crate) struct FlatLayer<'a> {
    pub(crate) layer: &'a Layer,
    pub(crate) doc_index: usize,
}

/// Frame labels by keyframe index (Flash emits one label per
/// labeled frame; conflicting labels on different layers at the
/// same index gate).
pub(crate) fn frame_labels<'a>(layers: &[&'a Layer]) -> Option<HashMap<usize, (&'a str, bool)>> {
    let mut labels: HashMap<usize, (&'a str, bool)> = HashMap::new();
    for layer in layers {
        for frame in &layer.frames {
            if let Some(name) = frame.label.as_deref() {
                let is_anchor = frame
                    .raw_attrs
                    .get("labelType")
                    .is_some_and(|t| t == "anchor");
                match labels.insert(frame.index, (name, is_anchor)) {
                    Some(existing) if existing != (name, is_anchor) => return None,
                    _ => {}
                }
            }
        }
    }
    Some(labels)
}

pub(crate) fn flatten_indexed<'a>(
    layers: &'a [Layer],
    out: &mut Vec<FlatLayer<'a>>,
    counter: &mut usize,
    nesting: usize,
) -> Option<()> {
    if nesting > MAX_NESTING_DEPTH {
        return None;
    }
    for layer in layers {
        let doc_index = *counter;
        *counter += 1;
        match layer.layer_type {
            LayerType::Folder => flatten_indexed(&layer.children, out, counter, nesting + 1)?,
            LayerType::Guide => {}
            _ => out.push(FlatLayer { layer, doc_index }),
        }
    }
    Some(())
}

/// Result of depth planning for one timeline.
pub(crate) struct DepthPlan {
    /// Element slot key → depth.
    pub(crate) depths: HashMap<String, u16>,
    /// Mask first depth → clip depth.
    pub(crate) mask_clips: HashMap<u16, u16>,
    /// Flat indices in mask groups (never merge shapes).
    pub(crate) no_merge: HashSet<usize>,
    /// Flat indices in bottom-up walk order.
    pub(crate) bottom_up: Vec<usize>,
}

/// Assign depths to every element slot of one layer, in
/// frame order. Slots are keyed by bottom-up layer position
/// and element index; assigning per layer (rather than by
/// first-appearance frame across the timeline) keeps each
/// layer's slots at its stack position.
#[expect(
    clippy::too_many_arguments,
    reason = "depth scan carries flat layers, slot map and cursor"
)]
fn assign_layer_depths(
    flat: &[FlatLayer<'_>],
    li_of_flat: &HashMap<usize, usize>,
    fi: usize,
    depths: &mut HashMap<String, u16>,
    next: &mut u16,
    stride: u16,
    track: &mut Option<u16>,
    track_first: bool,
) -> Option<()> {
    let li = *li_of_flat.get(&fi)?;
    let layer = flat[fi].layer;
    let mut frames: Vec<&ash_xfl::Frame> = layer.frames.iter().collect();
    frames.sort_by_key(|f| f.index);
    for frame in frames {
        for (ei, element) in frame.elements.iter().enumerate() {
            let mut slots = Vec::new();
            collect_slot_keys(element, &format!("{li}:{ei}"), &mut slots, 0)?;
            for slot in slots {
                if let Entry::Vacant(entry) = depths.entry(slot) {
                    let depth = *next;
                    entry.insert(depth);
                    match track {
                        _ if track_first && track.is_none() => *track = Some(depth),
                        _ if !track_first => {
                            *track = Some(match *track {
                                Some(t) => t.max(depth),
                                None => depth,
                            });
                        }
                        _ => {}
                    }
                    *next = next.checked_add(stride)?;
                }
            }
        }
    }
    Some(())
}

/// Mask groups in doc order: (mask flat index, masked flat
/// indices bottom-up).
fn mask_groups(
    flat: &[FlatLayer<'_>],
    bottom_up: &[usize],
    masked_by: &[Option<usize>],
) -> Vec<(usize, Vec<usize>)> {
    let mut groups = Vec::new();
    for (fi, f) in flat.iter().enumerate() {
        if f.layer.layer_type == LayerType::Mask {
            let masked: Vec<usize> = bottom_up
                .iter()
                .copied()
                .filter(|&mi| masked_by[mi] == Some(f.doc_index))
                .collect();
            groups.push((fi, masked));
        }
    }
    groups
}

/// Plan element depths for a flattened timeline (see module
/// docs). Slot keys use bottom-up layer positions, matching
/// the frame walk in `xfl_sprite`.
pub(crate) fn plan_depths(flat: &[FlatLayer<'_>], _total_frames: usize) -> Option<DepthPlan> {
    let bottom_up: Vec<usize> = (0..flat.len()).rev().collect();
    let li_of_flat: HashMap<usize, usize> = bottom_up
        .iter()
        .enumerate()
        .map(|(li, &fi)| (fi, li))
        .collect();
    let mask_docs: HashSet<usize> = flat
        .iter()
        .filter(|f| f.layer.layer_type == LayerType::Mask)
        .map(|f| f.doc_index)
        .collect();
    let masked_by: Vec<Option<usize>> = flat
        .iter()
        .map(|f| {
            f.layer
                .parent_layer_index
                .and_then(|p| usize::try_from(p).ok())
                .filter(|p| mask_docs.contains(p))
        })
        .collect();
    let groups = mask_groups(flat, &bottom_up, &masked_by);
    let in_group: HashSet<usize> = groups
        .iter()
        .flat_map(|(m, ms)| std::iter::once(*m).chain(ms.iter().copied()))
        .collect();
    let mut depths: HashMap<String, u16> = HashMap::new();
    let mut mask_clips: HashMap<u16, u16> = HashMap::new();
    // Flat index -> mask group, for the mask layer and its
    // masked layers. A group is assigned when the bottom-up
    // walk first reaches any member, at that stack position.
    let mut group_of: HashMap<usize, usize> = HashMap::new();
    for (gi, (mfi, masked)) in groups.iter().enumerate() {
        group_of.insert(*mfi, gi);
        for mi in masked {
            group_of.entry(*mi).or_insert(gi);
        }
    }
    let mut group_started = vec![false; groups.len()];
    let mut next_depth: u16 = 1;
    for &fi in &bottom_up {
        let Some(&gi) = group_of.get(&fi) else {
            assign_layer_depths(
                flat,
                &li_of_flat,
                fi,
                &mut depths,
                &mut next_depth,
                1,
                &mut None,
                true,
            )?;
            continue;
        };
        if group_started[gi] {
            continue;
        }
        group_started[gi] = true;
        let (mfi, masked) = &groups[gi];
        let mut first: Option<u16> = None;
        let mut masked_max: Option<u16> = None;
        assign_layer_depths(
            flat,
            &li_of_flat,
            *mfi,
            &mut depths,
            &mut next_depth,
            1,
            &mut first,
            true,
        )?;
        for &mi in masked {
            assign_layer_depths(
                flat,
                &li_of_flat,
                mi,
                &mut depths,
                &mut next_depth,
                2,
                &mut masked_max,
                false,
            )?;
        }
        if let (Some(fd), Some(md)) = (first, masked_max) {
            let clip = md.checked_add(2)?;
            mask_clips.insert(fd, clip);
            // Leave the clip depth itself unused; the next
            // layer above the group starts past it.
            next_depth = next_depth.max(clip.checked_add(1)?);
        }
    }
    Some(DepthPlan {
        depths,
        mask_clips,
        no_merge: in_group,
        bottom_up,
    })
}
