// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineSpriteTag`
//! (Java `SpriteTag`): nested tags are read as
//! stubs and resolved recursively until the End
//! tag. Documented deviations: nested stubs
//! reference a copied backing array (Java shares
//! the file array); nested resolution uses no SWF
//! version context (`resolve_tag`, equivalent to
//! the Java `swf == null` branches); timeline
//! back-references and serialization are
//! deferred.

use std::collections::HashSet;
use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::resolve_tag::{ResolvedTag, resolve_tag};
use super::tag::Tag;
use super::tag_stub::read_tag_stub;

/// DefineSprite tag (Java `DefineSpriteTag`).
#[derive(Debug, Clone)]
pub struct DefineSpriteTag {
    /// Base tag state (Java `SpriteTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Sprite id (Java `spriteId`).
    pub sprite_id: i32,
    /// Frame count (Java `frameCount`).
    pub frame_count: i32,
    /// Sub-tags without the trailing End (Java
    /// `subTags`, End removed into `has_end_tag`).
    pub sub_tags: Vec<ResolvedTag>,
    /// Has trailing End tag (Java `hasEndTag`).
    pub has_end_tag: bool,
}

impl DefineSpriteTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 39;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineSprite";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `SpriteTag`; empty sub-tag list).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            sprite_id: 0,
            frame_count: 0,
            sub_tags: Vec::new(),
            has_end_tag: false,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; nested tag list read until
    /// the End tag or stream exhaustion, with
    /// read errors ending the list like upstream
    /// EOF handling).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sprite_id = sis.read_ui16()?;
        let frame_count = sis.read_ui16()?;
        let remaining = sis.read_bytes_ex(sis.available())?;
        let backing: Arc<[u8]> = Arc::from(remaining);
        let mut stream = SwfInputStream::new(&backing);
        let mut sub_tags: Vec<ResolvedTag> = Vec::new();
        let mut has_end_tag = false;
        while stream.available() > 0 {
            let Ok(stub) = read_tag_stub(&backing, &mut stream) else {
                break;
            };
            let is_end = stub.tag.id == super::end_tag::EndTag::ID;
            if is_end {
                has_end_tag = true;
                break;
            }
            sub_tags.push(resolve_tag(&stub));
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            sprite_id,
            frame_count,
            sub_tags,
            has_end_tag,
        })
    }

    /// Needed characters (Java
    /// `DefineSpriteTag.getNeededCharacters`,
    /// DefineSpriteTag.java:486: placement-like
    /// sub-tags only). `StartSound2` sub-tags are
    /// skipped here — resolving them needs the SWF
    /// container, which this SWF-less signature
    /// lacks; the `needed_characters` dispatcher
    /// (which has the container) covers them.
    pub fn get_needed_characters<S: std::hash::BuildHasher + Default>(
        &self,
        needed: &mut HashSet<i32, S>,
    ) {
        let mut needed_classes: HashSet<String, S> = HashSet::with_hasher(S::default());
        for sub in &self.sub_tags {
            match sub {
                ResolvedTag::PlaceObject(t) => t.get_needed_characters(needed),
                ResolvedTag::PlaceObject2(t) => t.get_needed_characters(needed),
                ResolvedTag::PlaceObject3(t) => {
                    t.get_needed_characters(needed, &mut needed_classes);
                }
                ResolvedTag::PlaceObject4(t) => {
                    t.get_needed_characters(needed, &mut needed_classes);
                }
                ResolvedTag::StartSound(t) => t.get_needed_characters(needed),
                ResolvedTag::VideoFrame(t) => t.get_needed_characters(needed),
                _ => {}
            }
        }
    }
}

impl Default for DefineSpriteTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineSpriteTag {
    fn get_character_id(&self) -> i32 {
        self.sprite_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.sprite_id = character_id;
    }
}

impl CharacterIdTag for DefineSpriteTag {}

impl CharacterTag for DefineSpriteTag {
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
