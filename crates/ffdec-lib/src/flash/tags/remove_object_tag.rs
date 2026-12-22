// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.RemoveObjectTag`
//! (Java `RemoveTag` + `CharacterIdTag`).

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::depth_tag::DepthTag;
use super::base::remove_tag::RemoveTag;
use super::tag::Tag;

/// RemoveObject tag (Java `RemoveObjectTag`).
#[derive(Debug, Clone)]
pub struct RemoveObjectTag {
    /// Base tag state (Java `RemoveTag` superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Depth (Java `depth`).
    pub depth: i32,
}

impl RemoveObjectTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 5;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "RemoveObject";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            depth: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let depth = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            depth,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: adds `characterId`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.character_id);
    }

    /// Name properties (Java inherited from
    /// `RemoveTag`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        self.remove_name_properties(&self.tag.get_name_properties())
    }

    /// Export file name (Java inherited from
    /// `RemoveTag`).
    #[must_use]
    pub fn get_export_file_name(&self) -> String {
        self.remove_export_file_name(self.tag.get_export_file_name())
    }

    /// Name properties with the export name
    /// resolved via `SWF.getExportName`
    /// (Java `RemoveTag.getNameProperties`,
    /// RemoveTag.java:44-57).
    #[must_use]
    pub fn get_name_properties_with_export(
        &self,
        export_name: Option<&str>,
    ) -> HashMap<String, String> {
        self.remove_name_properties_with_export(&self.tag.get_name_properties(), export_name)
    }

    /// Export file name with the export name
    /// resolved via `SWF.getExportName`
    /// (Java `RemoveTag.getExportFileName`,
    /// RemoveTag.java:60-73).
    #[must_use]
    pub fn get_export_file_name_with_export(&self, export_name: Option<&str>) -> String {
        self.remove_export_file_name_with_export(self.tag.get_export_file_name(), export_name)
    }
}

impl Default for RemoveObjectTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for RemoveObjectTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for RemoveObjectTag {}

impl DepthTag for RemoveObjectTag {
    fn get_depth(&self) -> i32 {
        self.depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.depth = depth;
    }
}

impl RemoveTag for RemoveObjectTag {
    fn remove_character_id(&self) -> i32 {
        self.character_id
    }
}
