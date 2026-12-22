// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineButton2Tag`.
//! Documented deferrals: the `ButtonTag` timeline/
//! drawable machinery, serialization, and the
//! ASMSource script export (cond-action bytes raw).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::button_cond_action::ButtonCondAction;
use crate::flash::types::button_record::ButtonRecord;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use crate::flash::types::button_record::button_empty_frames;

/// DefineButton2 tag (Java `DefineButton2Tag`).
#[derive(Debug, Clone)]
pub struct DefineButton2Tag {
    /// Base tag state (Java `ButtonTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Button id (Java `buttonId`).
    pub button_id: i32,
    /// Reserved UB[7] (Java `reserved`).
    pub reserved: i32,
    /// Track-as-menu flag (Java `trackAsMenu`).
    pub track_as_menu: bool,
    /// Button records (Java `characters`).
    pub characters: Vec<ButtonRecord>,
    /// Conditional actions (Java `actions`; empty
    /// when the action offset is 0).
    pub actions: Vec<ButtonCondAction>,
}

impl DefineButton2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 34;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineButton2";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `ButtonTag`; `actions` starts empty).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            button_id: 0,
            reserved: 0,
            track_as_menu: false,
            characters: Vec::new(),
            actions: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let button_id = sis.read_ui16()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the UB[7] reserved long"
        )]
        let reserved = sis.read_ub(7)? as i32;
        let track_as_menu = sis.read_ub(1)? == 1;
        let action_offset = sis.read_ui16()?;
        let characters = sis.read_button_record_list(true)?;
        let actions = if action_offset > 0 {
            sis.read_button_cond_action_list(&data)?
        } else {
            Vec::new()
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            button_id,
            reserved,
            track_as_menu,
            characters,
            actions,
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

impl Default for DefineButton2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineButton2Tag {
    fn get_character_id(&self) -> i32 {
        self.button_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.button_id = character_id;
    }
}

impl CharacterIdTag for DefineButton2Tag {}

impl CharacterTag for DefineButton2Tag {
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

impl DefineButton2Tag {
    /// Empty button frames (Java
    /// `ButtonTag.getEmptyFrames`): states
    /// with no record.
    #[must_use]
    pub fn get_empty_frames(&self) -> HashSet<i32> {
        button_empty_frames(&self.characters)
    }
}
