//! Multi-scene document lowering: every `DOMTimeline` is
//! one scene of the main movie, concatenated in document
//! order. Each scene starts from an empty stage (the
//! previous scene's still-placed depths are removed at
//! the boundary), and a `DefineSceneAndFrameLabelData`
//! tag records the scene names/offsets and frame labels
//! so name-based seeks (`gotoAndStop(frame, "Main")`)
//! resolve.

use crate::xfl_place::{MAX_NESTING_DEPTH, Placement};
use crate::xfl_sprite::Lowerer;
use ash_xfl::{DomDocument, Layer};
use std::collections::HashMap;

/// Sorted depth keys of a placement map (scene-boundary
/// remove order).
pub(crate) fn sorted_depth_keys(map: &HashMap<u16, Placement<'_>>) -> Vec<u16> {
    let mut depths: Vec<u16> = map.keys().copied().collect();
    depths.sort_unstable();
    depths
}

/// Total frame span of a layer tree (max frame end over all
/// layers, folder children recursed).
pub(crate) fn layer_frame_count(layers: &[Layer]) -> usize {
    fn walk(layers: &[Layer], nesting: usize) -> usize {
        if nesting > MAX_NESTING_DEPTH {
            return 0;
        }
        let mut max = 0;
        for layer in layers {
            for frame in &layer.frames {
                max = max.max(frame.index.saturating_add(frame.duration as usize));
            }
            max = max.max(walk(&layer.children, nesting + 1));
        }
        max
    }
    walk(layers, 0)
}

impl<'a> Lowerer<'a> {
    pub(crate) fn append_document_scenes(
        &mut self,
        document: &'a DomDocument,
        allow_scripts: bool,
    ) -> Option<Vec<swf::Tag<'a>>> {
        let multi_scene = document.timelines.len() > 1;
        let mut tags: Vec<swf::Tag<'a>> = Vec::new();
        let mut scenes: Vec<swf::FrameLabelData<'a>> = Vec::new();
        let mut frame_labels: Vec<swf::FrameLabelData<'a>> = Vec::new();
        let mut frame_offset: u32 = 0;
        let mut prev_depths: Vec<u16> = Vec::new();
        for timeline in &document.timelines {
            if multi_scene {
                scenes.push(swf::FrameLabelData {
                    frame_num: frame_offset,
                    label: swf::SwfStr::from_utf8_str(timeline.name.as_deref().unwrap_or("Scene")),
                });
                let mut flat = Vec::new();
                crate::xfl_mask::flatten_indexed(&timeline.layers, &mut flat, &mut 0, 0)?;
                let layers: Vec<&Layer> = flat.iter().map(|f| f.layer).collect();
                let labels = crate::xfl_mask::frame_labels(&layers)?;
                let mut at: Vec<(usize, &str)> = labels
                    .iter()
                    .map(|(index, (name, _))| (*index, *name))
                    .collect();
                at.sort_unstable();
                for (index, name) in at {
                    frame_labels.push(swf::FrameLabelData {
                        frame_num: u32::try_from(index).ok()? + frame_offset,
                        label: swf::SwfStr::from_utf8_str(name),
                    });
                }
                for depth in &prev_depths {
                    tags.push(swf::Tag::RemoveObject(swf::RemoveObject {
                        depth: *depth,
                        character_id: None,
                    }));
                }
            }
            let (tl_tags, tl_frames, tl_depths) = self.timeline_tags(timeline, 0, allow_scripts)?;
            tags.extend(tl_tags);
            prev_depths = tl_depths;
            frame_offset = frame_offset.checked_add(u32::from(tl_frames))?;
            if frame_offset > u32::from(u16::MAX) {
                return None;
            }
        }
        if multi_scene {
            tags.insert(
                0,
                swf::Tag::DefineSceneAndFrameLabelData(swf::DefineSceneAndFrameLabelData {
                    scenes,
                    frame_labels,
                }),
            );
        }
        Some(tags)
    }
}
