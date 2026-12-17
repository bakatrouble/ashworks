// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Scene.java` data core.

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
}
