// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineScalingGridTag`
//! (the export-rectangle/matrix conversion helpers
//! are deferred with the export slices).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineScalingGrid tag (Java
/// `DefineScalingGridTag`).
#[derive(Debug, Clone)]
pub struct DefineScalingGridTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Splitter rect (Java `splitter`).
    pub splitter: Rect,
}

impl DefineScalingGridTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 78;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineScalingGrid";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `splitter = new RECT()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            splitter: Rect::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let splitter = sis.read_rect()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            splitter,
        })
    }
}

impl Default for DefineScalingGridTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineScalingGridTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineScalingGridTag {}

impl CharacterModifier for DefineScalingGridTag {}
