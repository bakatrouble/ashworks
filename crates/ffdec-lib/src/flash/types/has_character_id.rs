// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.HasCharacterId`.

/// Character-id bearing object (Java
/// `HasCharacterId` interface).
pub trait HasCharacterId {
    /// Character id getter (Java `getCharacterId`).
    fn get_character_id(&self) -> i32;

    /// Character id setter (Java `setCharacterId`).
    fn set_character_id(&mut self, character_id: i32);
}
