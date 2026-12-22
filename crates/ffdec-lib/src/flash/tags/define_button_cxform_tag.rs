// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineButtonCxformTag`
//! (serialization deferred with the reflective tag
//! machinery).

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::cxform::Cxform;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineButtonCxform tag (Java
/// `DefineButtonCxformTag`).
#[derive(Debug, Clone)]
pub struct DefineButtonCxformTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Button id (Java `buttonId`).
    pub button_id: i32,
    /// Button color transform (Java
    /// `buttonColorTransform`; fresh ctor sets
    /// `new CXFORM()`).
    pub button_color_transform: Cxform,
}

impl DefineButtonCxformTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 23;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineButtonCxform";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `buttonColorTransform = new CXFORM()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            button_id: 0,
            button_color_transform: Cxform::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let button_id = sis.read_ui16()?;
        let button_color_transform = sis.read_cxform()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            button_id,
            button_color_transform,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.button_id);
    }

    /// Name properties (Java `getNameProperties`:
    /// base + `bid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("bid".to_string(), self.button_id.to_string());
        ret
    }
}

impl Default for DefineButtonCxformTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineButtonCxformTag {
    fn get_character_id(&self) -> i32 {
        self.button_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.button_id = character_id;
    }
}

impl CharacterIdTag for DefineButtonCxformTag {}

impl CharacterModifier for DefineButtonCxformTag {}
