// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.ImageTag`
//! (Java abstract class over `DrawableTag`): the
//! `characterID` storage contract. Documented
//! deferrals: the abstract image accessors
//! (`getImage`/`setImage`/dimensions/format
//! detection over `SerializableImage`) and the
//! `DrawableTag` rendering surface are not ported.

use std::collections::HashSet;

use super::character_id_tag::CharacterIdTag;
use crate::flash::types::has_character_id::HasCharacterId;

/// Image tag behavior (Java abstract `ImageTag`
/// class, core).
pub trait ImageTag: CharacterIdTag {
    /// Character id storage (Java `characterID`).
    fn image_character_id(&self) -> i32;

    /// Character id storage mutably.
    fn set_image_character_id(&mut self, character_id: i32);

    /// Needed characters (Java `CharacterTag`
    /// default adds the character id; image
    /// subclasses in this slice keep the default).
    fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.image_character_id());
    }
}

impl<T: ImageTag> HasCharacterId for T {
    fn get_character_id(&self) -> i32 {
        self.image_character_id()
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.set_image_character_id(character_id);
    }
}
