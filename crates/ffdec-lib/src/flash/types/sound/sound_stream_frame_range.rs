// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.sound.SoundStreamFrameRange`
//! (the timeline range assembly that fills `blocks`
//! is deferred with the timeline slice).

use crate::flash::tags::sound_stream_block_tag::SoundStreamBlockTag;

/// Sound stream frame range (Java
/// `SoundStreamFrameRange` core).
#[derive(Debug, Clone, Default)]
pub struct SoundStreamFrameRange {
    /// Blocks in the range (Java `blocks`).
    pub blocks: Vec<SoundStreamBlockTag>,
}
