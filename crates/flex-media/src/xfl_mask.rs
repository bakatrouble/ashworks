//! XFL mask-layer depth planning (slice M).
//!
//! Pinned from paired BreastExpPlus/superbelly exports: the
//! mask shape places at depth 1 with `clip_depth` set to the
//! last masked depth + 2 (4 for one masked layer, 6 for two);
//! masked layers consume two depths per element slot (2, 4, …);
//! remaining layers continue bottom-up after the clip slot.
//! Without mask layers this reduces to the plain bottom-up
//! sequential scan. Multiple mask groups per timeline do not
//! occur in the corpus; the clip shift is applied per group
//! in doc order.

use crate::xfl_place::{MAX_NESTING_DEPTH, collect_slot_keys, covering_frame};
use flex_xfl::{Layer, LayerType};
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
/// same index gate — none in the corpus).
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

#[allow(
    clippy::too_many_arguments,
    reason = "depth scan carries flat layers, slot map and cursor"
)]
fn assign_layer_depths(
    flat: &[FlatLayer<'_>],
    li_of_flat: &HashMap<usize, usize>,
    fi: usize,
    frame_index: usize,
    depths: &mut HashMap<String, u16>,
    next: &mut u16,
    stride: u16,
    track: &mut Option<u16>,
    track_first: bool,
) -> Option<()> {
    let li = *li_of_flat.get(&fi)?;
    let Some(frame) = covering_frame(flat[fi].layer, frame_index) else {
        return Some(());
    };
    for (ei, element) in frame.elements.iter().enumerate() {
        let mut slots = Vec::new();
        collect_slot_keys(element, &format!("{li}:{ei}"), &mut slots, 0)?;
        for slot in slots {
            if let std::collections::hash_map::Entry::Vacant(entry) = depths.entry(slot) {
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
pub(crate) fn plan_depths(flat: &[FlatLayer<'_>], total_frames: usize) -> Option<DepthPlan> {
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
    let mut group_first: Vec<Option<u16>> = vec![None; groups.len()];
    let mut group_masked_max: Vec<Option<u16>> = vec![None; groups.len()];
    let mut next_depth: u16 = 1;
    for f in 0..total_frames {
        for (gi, (mfi, masked)) in groups.iter().enumerate() {
            assign_layer_depths(
                flat,
                &li_of_flat,
                *mfi,
                f,
                &mut depths,
                &mut next_depth,
                1,
                &mut group_first[gi],
                true,
            )?;
            for &mi in masked {
                assign_layer_depths(
                    flat,
                    &li_of_flat,
                    mi,
                    f,
                    &mut depths,
                    &mut next_depth,
                    2,
                    &mut group_masked_max[gi],
                    false,
                )?;
            }
        }
        for &fi in &bottom_up {
            if !in_group.contains(&fi) {
                assign_layer_depths(
                    flat,
                    &li_of_flat,
                    fi,
                    f,
                    &mut depths,
                    &mut next_depth,
                    1,
                    &mut None,
                    true,
                )?;
            }
        }
    }
    for (gi, _) in groups.iter().enumerate() {
        if let (Some(fd), Some(md)) = (group_first[gi], group_masked_max[gi])
            && let Some(clip) = md.checked_add(2)
        {
            mask_clips.insert(fd, clip);
            for d in depths.values_mut() {
                if *d >= clip {
                    *d = d.checked_add(1)?;
                }
            }
        }
    }
    Some(DepthPlan {
        depths,
        mask_clips,
        no_merge: in_group,
        bottom_up,
    })
}
