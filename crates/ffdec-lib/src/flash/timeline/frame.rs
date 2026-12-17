// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Frame.java` data core (copy
//! constructor + fields; tree-item/export
//! surfaces deferred — see `super` module
//! doc).

use std::collections::BTreeMap;

use crate::flash::tags::do_action_tag::DoActionTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::rgb::Rgb;
use crate::flash::types::sound_info::SoundInfo;

use super::depth_state::DepthState;

/// One timeline frame (Java `Frame` core).
#[derive(Debug, Clone)]
pub struct Frame {
    /// Frame index (Java `frame`).
    pub frame: i32,
    /// Layers by depth (Java `layers`).
    pub layers: BTreeMap<i32, DepthState>,
    /// Background color (Java
    /// `backgroundColor`; starts transparent
    /// black like Java `new RGBA(0,0,0,0)` —
    /// port `Rgb` has no alpha, stored as-is).
    pub background_color: Rgb,
    /// Sound ids (Java `sounds`).
    pub sounds: Vec<i32>,
    /// Sound class names (Java `soundClasses`).
    pub sound_classes: Vec<Option<String>>,
    /// Sound infos (Java `soundInfos`).
    pub sound_infos: Vec<SoundInfo>,
    /// DoAction tags (Java `actions`).
    pub actions: Vec<DoActionTag>,
    /// Nested tags (Java `innerTags`).
    pub inner_tags: Vec<ResolvedTag>,
    /// All tags in frame (Java `allInnerTags`).
    pub all_inner_tags: Vec<ResolvedTag>,
    /// ShowFrame tag (Java `showFrameTag`).
    pub show_frame_tag: Option<Box<ResolvedTag>>,
    /// Layers changed marker (Java
    /// `layersChanged`).
    pub layers_changed: bool,
    /// Frame labels (Java `labels`).
    pub labels: Vec<String>,
    /// Named anchors (Java `namedAnchors`).
    pub named_anchors: Vec<bool>,
}

impl Frame {
    /// Fresh frame (Java `(Timeline, int)`
    /// ctor core).
    #[must_use]
    pub fn new(frame: i32) -> Self {
        Self {
            frame,
            layers: BTreeMap::new(),
            background_color: Rgb {
                red: 0,
                green: 0,
                blue: 0,
            },
            sounds: Vec::new(),
            sound_classes: Vec::new(),
            sound_infos: Vec::new(),
            actions: Vec::new(),
            inner_tags: Vec::new(),
            all_inner_tags: Vec::new(),
            show_frame_tag: None,
            layers_changed: false,
            labels: Vec::new(),
            named_anchors: Vec::new(),
        }
    }

    /// Successor frame copying layers (Java
    /// `(Frame, int)` copy constructor).
    #[must_use]
    pub fn next_frame(previous: &Frame, frame: i32) -> Self {
        let mut layers: BTreeMap<i32, DepthState> = BTreeMap::new();
        for (depth, state) in &previous.layers {
            layers.insert(
                *depth,
                DepthState::copy_from(state, previous.frame, state.place_frame, true),
            );
        }
        // Java copy ctor passes `this` as the
        // frame for copies; frame indices are
        // the port equivalent (see module doc
        // of `super`).
        for state in layers.values_mut() {
            state.frame = frame;
        }
        Self {
            frame,
            layers,
            background_color: previous.background_color,
            sounds: Vec::new(),
            sound_classes: Vec::new(),
            sound_infos: Vec::new(),
            actions: Vec::new(),
            inner_tags: Vec::new(),
            all_inner_tags: Vec::new(),
            show_frame_tag: None,
            layers_changed: false,
            labels: Vec::new(),
            named_anchors: Vec::new(),
        }
    }

    /// Layer at a depth (Java `layers.get`).
    #[must_use]
    pub fn layer(&self, depth: i32) -> Option<&DepthState> {
        self.layers.get(&depth)
    }
}

impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        // Java equality is (timeline, frame);
        // the port compares the frame index
        // only (no timeline back-reference).
        self.frame == other.frame
    }
}

impl Eq for Frame {}
