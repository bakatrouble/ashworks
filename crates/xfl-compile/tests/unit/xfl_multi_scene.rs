//! Multi-scene document lowering: every `DOMTimeline` is one
//! scene of the main movie. Scenes concatenate in document
//! order behind a `DefineSceneAndFrameLabelData` tag (scene
//! names/offsets + frame labels), each scene starts from an
//! empty stage, and name-based seeks
//! (`gotoAndStop(frame, "Main")`) resolve against the tag.

use super::xfl::{frame_with, layer_with, rect_interior, shape_element, timeline_with};

fn scene_timeline(name: &str, labeled: bool) -> ash_xfl::Timeline {
    let mut frame = frame_with(vec![shape_element(rect_interior())], 0, None);
    if labeled {
        frame.label = Some("start".to_string());
    }
    let mut timeline = timeline_with(vec![layer_with(
        "Layer 1",
        ash_xfl::LayerType::Normal,
        vec![frame],
    )]);
    timeline.name = Some(name.to_string());
    timeline
}

#[test]
fn multi_scene_document_concatenates_with_scene_data() {
    let doc = ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![
            scene_timeline("Preloader", false),
            scene_timeline("Main", true),
        ],
    };
    let tags = ash_xfl_compile::lower_document(&doc, &[]).expect("multi-scene document lowers");

    let scene_tags: Vec<_> = tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineSceneAndFrameLabelData(data) => Some(data),
            _ => None,
        })
        .collect();
    assert_eq!(scene_tags.len(), 1, "exactly one scene-data tag: {tags:?}");
    let data = scene_tags[0];
    let scenes: Vec<(u32, String)> = data
        .scenes
        .iter()
        .map(|s| {
            (
                s.frame_num,
                String::from_utf8_lossy(s.label.as_bytes()).into_owned(),
            )
        })
        .collect();
    assert_eq!(
        scenes,
        vec![(0, "Preloader".to_string()), (1, "Main".to_string())],
        "scene names and global offsets"
    );
    let labels: Vec<(u32, String)> = data
        .frame_labels
        .iter()
        .map(|s| {
            (
                s.frame_num,
                String::from_utf8_lossy(s.label.as_bytes()).into_owned(),
            )
        })
        .collect();
    assert_eq!(labels, vec![(1, "start".to_string())]);

    let show_frames: Vec<usize> = tags
        .iter()
        .enumerate()
        .filter_map(|(i, tag)| matches!(tag, swf::Tag::ShowFrame).then_some(i))
        .collect();
    assert_eq!(show_frames.len(), 2, "one frame per scene: {tags:?}");
    let scene_at = tags
        .iter()
        .position(|tag| matches!(tag, swf::Tag::DefineSceneAndFrameLabelData(_)));
    assert!(
        scene_at.is_some_and(|at| at < show_frames[0]),
        "scene data precedes the first ShowFrame"
    );
    // The second scene starts from an empty stage: the first
    // scene's still-placed depth is removed between the two
    // ShowFrames.
    let removed_between = tags[show_frames[0] + 1..show_frames[1]]
        .iter()
        .any(|tag| matches!(tag, swf::Tag::RemoveObject(_)));
    assert!(removed_between, "boundary remove present: {tags:?}");
}

#[test]
fn single_scene_document_emits_no_scene_data() {
    let doc = ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![scene_timeline("Main", true)],
    };
    let tags = ash_xfl_compile::lower_document(&doc, &[]).expect("single-scene document lowers");
    assert!(
        !tags
            .iter()
            .any(|tag| matches!(tag, swf::Tag::DefineSceneAndFrameLabelData(_))),
        "single scene needs no scene-data tag: {tags:?}"
    );
}
