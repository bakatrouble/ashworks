// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineButtonTag`.
//! Documented deferrals: the `ButtonTag` timeline/
//! drawable machinery and `ASMSourceContainer`
//! script export (action bytes kept raw).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::button_record::ButtonRecord;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;
use crate::flash::types::button_record::button_empty_frames;

/// DefineButton tag (Java `DefineButtonTag`).
#[derive(Debug, Clone)]
pub struct DefineButtonTag {
    /// Base tag state (Java `ButtonTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Button id (Java `buttonId`).
    pub button_id: i32,
    /// Button records (Java `characters`).
    pub characters: Vec<ButtonRecord>,
    /// Raw button action bytes (Java `actionBytes`;
    /// AS parsing deferred).
    pub action_bytes: ByteArrayRange,
}

impl DefineButtonTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 7;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineButton";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `ButtonTag`; empty record list/action bytes).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            button_id: 0,
            characters: Vec::new(),
            action_bytes: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let button_id = sis.read_ui16()?;
        let characters = sis.read_button_record_list(false)?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let action_bytes = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            button_id,
            characters,
            action_bytes,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: record character ids).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        for record in &self.characters {
            needed.insert(record.character_id);
        }
    }
}

impl Default for DefineButtonTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineButtonTag {
    fn get_character_id(&self) -> i32 {
        self.button_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.button_id = character_id;
    }
}

impl CharacterIdTag for DefineButtonTag {}

impl CharacterTag for DefineButtonTag {
    fn export_name(&self) -> &Option<String> {
        &self.export_name
    }

    fn export_name_mut(&mut self) -> &mut Option<String> {
        &mut self.export_name
    }

    fn class_names(&self) -> &Vec<String> {
        &self.class_names
    }

    fn class_names_mut(&mut self) -> &mut Vec<String> {
        &mut self.class_names
    }
}

impl DefineButtonTag {
    /// Empty button frames (Java
    /// `ButtonTag.getEmptyFrames`): states
    /// with no record.
    #[must_use]
    pub fn get_empty_frames(&self) -> HashSet<i32> {
        button_empty_frames(&self.characters)
    }
}
