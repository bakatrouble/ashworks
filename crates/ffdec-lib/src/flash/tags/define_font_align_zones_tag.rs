// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DefineFontAlignZonesTag`.

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::zone_record::ZoneRecord;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineFontAlignZones tag (Java
/// `DefineFontAlignZonesTag`).
#[derive(Debug, Clone)]
pub struct DefineFontAlignZonesTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Font id (Java `fontID`).
    pub font_id: i32,
    /// CSM table hint UB[2] (Java `CSMTableHint`).
    pub csm_table_hint: i32,
    /// Reserved UB[6] (Java `reserved`).
    pub reserved: i32,
    /// Zone table (Java `zoneTable`).
    pub zone_table: Vec<ZoneRecord>,
}

impl DefineFontAlignZonesTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 73;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFontAlignZones";

    /// Fresh tag (Java `(SWF)` constructor; field
    /// defaults are zero/empty).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            font_id: 0,
            csm_table_hint: 0,
            reserved: 0,
            zone_table: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) casts of the UB field longs"
        )]
        let csm_table_hint = sis.read_ub(2)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB field long"
        )]
        let reserved = sis.read_ub(6)? as i32;
        let mut zone_table: Vec<ZoneRecord> = Vec::new();
        while sis.available() > 0 {
            zone_table.push(sis.read_zone_record()?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            csm_table_hint,
            reserved,
            zone_table,
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `fid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("fid".to_string(), self.font_id.to_string());
        ret
    }
}

impl Default for DefineFontAlignZonesTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFontAlignZonesTag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFontAlignZonesTag {}

impl CharacterModifier for DefineFontAlignZonesTag {}
