// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.CSMSettingsTag`.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::tag::Tag;

/// CSMSettings tag (Java `CSMSettingsTag`).
#[derive(Debug, Clone)]
pub struct CsmSettingsTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Text id (Java `textID`).
    pub text_id: i32,
    /// Use-flash-type UB[2] (Java `useFlashType`).
    pub use_flash_type: i32,
    /// Grid-fit UB[3] (Java `gridFit`).
    pub grid_fit: i32,
    /// Reserved UB[3] (Java `reserved`).
    pub reserved: i32,
    /// Thickness (Java `thickness`, FLOAT).
    pub thickness: f32,
    /// Sharpness (Java `sharpness`, FLOAT).
    pub sharpness: f32,
    /// Reserved2 UI8 (Java `reserved2`).
    pub reserved2: i32,
}

impl CsmSettingsTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 74;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "CSMSettings";

    /// Fresh tag (Java `(SWF)` constructor; field
    /// defaults are zero).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            text_id: 0,
            use_flash_type: 0,
            grid_fit: 0,
            reserved: 0,
            thickness: 0.0,
            sharpness: 0.0,
            reserved2: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let text_id = sis.read_ui16()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) casts of the UB field longs"
        )]
        let use_flash_type = sis.read_ub(2)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB field long"
        )]
        let grid_fit = sis.read_ub(3)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB field long"
        )]
        let reserved = sis.read_ub(3)? as i32;
        let thickness = sis.read_float()?;
        let sharpness = sis.read_float()?;
        let reserved2 = sis.read_ui8()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            text_id,
            use_flash_type,
            grid_fit,
            reserved,
            thickness,
            sharpness,
            reserved2,
        })
    }
}

impl Default for CsmSettingsTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for CsmSettingsTag {
    fn get_character_id(&self) -> i32 {
        self.text_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.text_id = character_id;
    }
}

impl CharacterIdTag for CsmSettingsTag {}
