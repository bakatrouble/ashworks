// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DoInitActionTag`.
//! Documented deferrals: full AS1/2 action parsing
//! (minimal sequential reader landed 6e-59; model
//! items deferred) and the `ASMSource` script
//! export (script names default `"-"` like the
//! Java field initializers).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;
use crate::flash::action::ActionList;
use crate::flash::action::reader::read_action_list_from_bytes;

/// DoInitAction tag (Java `DoInitActionTag`).
#[derive(Debug, Clone)]
pub struct DoInitActionTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Sprite id (Java `spriteId`).
    pub sprite_id: i32,
    /// Raw action bytes (Java `actionBytes`).
    pub action_bytes: ByteArrayRange,
    /// Script name (Java `scriptName`, default
    /// `"-"`).
    pub script_name: String,
    /// Exported script name (Java
    /// `exportedScriptName`, default `"-"`).
    pub exported_script_name: String,
}

impl DoInitActionTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 59;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DoInitAction";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `actionBytes = ByteArrayRange.EMPTY`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            sprite_id: 0,
            action_bytes: ByteArrayRange::empty(),
            script_name: "-".to_string(),
            exported_script_name: "-".to_string(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sprite_id = sis.read_ui16()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let action_bytes = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            sprite_id,
            action_bytes,
            script_name: "-".to_string(),
            exported_script_name: "-".to_string(),
        })
    }

    /// Sets the script name (Java `setScriptName`).
    pub fn set_script_name(&mut self, script_name: &str) {
        self.script_name = script_name.to_string();
    }

    /// Parses the action bytes with the minimal
    /// sequential reader (6e-59; the full reader lands
    /// with the action-model slices). The byte window
    /// is copied out of the shared backing array.
    #[must_use]
    pub fn actions(&self, version: i32) -> ActionList {
        read_action_list_from_bytes(&self.action_bytes.get_range_data(), version)
    }
}

impl Default for DoInitActionTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DoInitActionTag {
    fn get_character_id(&self) -> i32 {
        self.sprite_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.sprite_id = character_id;
    }
}

impl CharacterIdTag for DoInitActionTag {}
