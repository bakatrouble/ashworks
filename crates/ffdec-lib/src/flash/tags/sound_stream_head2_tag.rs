// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.SoundStreamHead2Tag`
//! (deferrals as `SoundStreamHeadTag`).

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::sound_stream_head_type_tag::SoundStreamHeadTypeTag;
use super::sound_stream_head_tag::{SoundStreamHeadFields, read_head_fields};
use super::tag::Tag;

/// SoundStreamHead2 tag (Java `SoundStreamHead2Tag`).
#[derive(Debug, Clone)]
pub struct SoundStreamHead2Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Head fields (Java field declarations).
    pub fields: SoundStreamHeadFields,
    /// Virtual character id (Java
    /// `virtualCharacterId`, default -1).
    pub virtual_character_id: i32,
}

impl SoundStreamHead2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 45;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SoundStreamHead2";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            fields: SoundStreamHeadFields::default(),
            virtual_character_id: -1,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let fields = read_head_fields(sis)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            fields,
            virtual_character_id: -1,
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `cid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("cid".to_string(), self.virtual_character_id.to_string());
        ret
    }
}

impl Default for SoundStreamHead2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for SoundStreamHead2Tag {
    fn get_character_id(&self) -> i32 {
        self.virtual_character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.virtual_character_id = character_id;
    }
}

impl CharacterIdTag for SoundStreamHead2Tag {}

impl SoundStreamHeadTypeTag for SoundStreamHead2Tag {
    fn get_sound_size(&self) -> bool {
        self.fields.stream_sound_size
    }

    fn get_sound_sample_count(&self) -> i64 {
        i64::from(self.fields.stream_sound_sample_count)
    }
}
