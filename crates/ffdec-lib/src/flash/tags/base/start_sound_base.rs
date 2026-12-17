// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.StartSoundBase`.
//! Documented deviation: `getSwf()` omitted (tags
//! carry no SWF back-reference in the port yet).

use crate::flash::types::sound_info::SoundInfo;

/// Start-sound base behavior (Java `StartSoundBase`
/// interface).
pub trait StartSoundBase {
    /// Sound id (Java `getSoundId`).
    fn get_sound_id(&self) -> i32;

    /// Sound class name (Java `getSoundClassName`;
    /// `None` for Java `null` from id-based tags).
    fn get_sound_class_name(&self) -> Option<&str>;

    /// Sound info (Java `getSoundInfo`).
    fn get_sound_info(&self) -> &SoundInfo;

    /// Sets sound info (Java `setSoundInfo`).
    fn set_sound_info(&mut self, sound_info: SoundInfo);
}
