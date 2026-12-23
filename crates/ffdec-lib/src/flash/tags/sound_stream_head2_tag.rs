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
use crate::flash::types::sound::export_format::SoundExportFormat;
use crate::flash::types::sound::sound_format::SoundFormat;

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

    /// Export format (Java `getExportFormat`,
    /// SoundStreamHead2Tag.java:157-177).
    #[must_use]
    pub fn get_export_format(&self) -> SoundExportFormat {
        // MP3 bitrate probe deferred here: `get_export_format`
        // has no `Swf` (the trait probe needs timeline ranges
        // via `&Swf`); `false` takes the Java
        // <=160kbps branch.
        self.fields.export_format(false)
    }

    /// Sound format (Java `getSoundFormat`,
    /// SoundStreamHead2Tag.java:246-249).
    #[must_use]
    pub fn get_sound_format(&self) -> SoundFormat {
        self.fields.sound_format()
    }

    /// Initial latency (Java `getInitialLatency`
    /// :313-315).
    #[must_use]
    pub const fn get_initial_latency(&self) -> i32 {
        self.fields.initial_latency()
    }

    /// FLA export name (Java `getFlaExportName`
    /// :308-310).
    #[must_use]
    pub fn get_fla_export_name(&self) -> String {
        format!("sound{}", self.virtual_character_id)
    }

    /// Import supported (Java `importSupported`
    /// :213-215).
    #[must_use]
    pub const fn import_supported(&self) -> bool {
        true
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
