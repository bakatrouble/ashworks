// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `SoundStreamFrameRange.java`
//! data fields (head back-reference dropped;
//! blocks hold cloned tags).

use crate::flash::tags::resolved_tag::ResolvedTag;

/// Frame range of a sound stream (Java
/// `SoundStreamFrameRange` core).
#[derive(Debug, Clone)]
pub struct SoundStreamFrameRange {
    /// First frame (Java `startFrame`).
    pub start_frame: i32,
    /// Last frame (Java `endFrame`).
    pub end_frame: i32,
    /// Stream blocks (Java `blocks`).
    pub blocks: Vec<Box<ResolvedTag>>,
    /// Character id of the head (Java head's
    /// `characterId`, set during populate).
    pub head_character_id: i32,
}

impl SoundStreamFrameRange {
    /// Fresh range (Java ctor core).
    #[must_use]
    pub const fn new(head_character_id: i32) -> Self {
        Self {
            start_frame: -1,
            end_frame: -1,
            blocks: Vec::new(),
            head_character_id,
        }
    }
}
