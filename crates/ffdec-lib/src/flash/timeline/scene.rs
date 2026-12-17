// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Scene.java` + `SceneFrame.java`
//! data core (FLEX-224). Deviations: the SWF
//! back-reference is dropped (tree/openable
//! plumbing has no port equivalent);
//! `getSceneFrame` returns `None` out of range
//! instead of throwing (port getter idiom);
//! `SceneFrame::frame` takes the timeline
//! explicitly instead of the cached
//! `swf.getTimeline()`.

use std::fmt;

use super::builder::Timeline;
use super::frame::Frame;

/// One timeline scene (Java `Scene` core;
/// tree-item/openable back-refs dropped).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    /// First frame index (Java `startFrame`).
    pub start_frame: i32,
    /// Last frame index (Java `endFrame`).
    pub end_frame: i32,
    /// Scene name (Java `name`).
    pub name: String,
}

impl Scene {
    /// Constructs a scene (Java ctor).
    #[must_use]
    pub const fn new(start_frame: i32, end_frame: i32, name: String) -> Self {
        Self {
            start_frame,
            end_frame,
            name,
        }
    }

    /// Display name (Java `getSceneName`).
    #[must_use]
    pub fn scene_name(&self) -> &str {
        &self.name
    }

    /// Frames in this scene (Java
    /// `getSceneFrameCount`).
    #[must_use]
    pub const fn get_scene_frame_count(&self) -> i32 {
        self.end_frame - self.start_frame + 1
    }

    /// Scene frame at a scene-relative index
    /// (Java `getSceneFrame`; `None` out of
    /// range where Java throws).
    #[must_use]
    pub fn get_scene_frame(&self, scene_frame_index: i32) -> Option<SceneFrame> {
        if scene_frame_index < 0 || scene_frame_index >= self.get_scene_frame_count() {
            return None;
        }
        Some(SceneFrame::new(
            self.clone(),
            self.start_frame + scene_frame_index,
        ))
    }
}

/// One frame within a scene (Java
/// `SceneFrame`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneFrame {
    /// Owning scene (Java `scene`).
    pub scene: Scene,
    /// Main-timeline frame index (Java
    /// `realFrameIndex`).
    pub real_frame_index: i32,
}

impl SceneFrame {
    /// Constructs a scene frame (Java ctor).
    #[must_use]
    pub const fn new(scene: Scene, real_frame_index: i32) -> Self {
        Self {
            scene,
            real_frame_index,
        }
    }

    /// Scene-relative frame index (Java
    /// `getSceneFrameIndex`).
    #[must_use]
    pub const fn get_scene_frame_index(&self) -> i32 {
        self.real_frame_index - self.scene.start_frame
    }

    /// Timeline frame (Java `getFrame` via
    /// the SWF's cached timeline; port passes
    /// the timeline explicitly).
    #[must_use]
    pub fn frame<'a>(&self, timeline: &'a Timeline) -> Option<&'a Frame> {
        timeline.get_frame(self.real_frame_index)
    }
}

impl fmt::Display for SceneFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Java toString: "scene frame <1-based>".
        write!(f, "scene frame {}", self.get_scene_frame_index() + 1)
    }
}
