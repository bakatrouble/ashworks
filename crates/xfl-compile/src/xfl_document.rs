//! Multi-scene document lowering: every `DOMTimeline` is
//! one scene of the main movie, concatenated in document
//! order. Each scene starts from an empty stage (the
//! previous scene's still-placed depths are removed at
//! the boundary), and a `DefineSceneAndFrameLabelData`
//! tag records the scene names/offsets and frame labels
//! so name-based seeks (`gotoAndStop(frame, "Main")`)
//! resolve.

use crate::xfl_sprite::Lowerer;
use ash_xfl::{DomDocument, Layer};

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
