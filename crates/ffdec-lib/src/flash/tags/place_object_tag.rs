// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.PlaceObjectTag`.
//! Documented deferrals: serialization
//! (`getData`/`writeTagWithMatrix`) and the
//! `PlaceObjectTypeTag` accessors typed by
//! unported types (filters/clip actions/AMF).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::color_transform::ColorTransform;
use crate::flash::types::cxform::Cxform;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;

use super::base::character_id_tag::CharacterIdTag;
use super::base::depth_tag::DepthTag;
use super::base::place_object_type_tag::PlaceObjectTypeTag;
use super::tag::Tag;
use crate::flash::types::filters::filter::Filter;

/// PlaceObject tag (Java `PlaceObjectTag`).
#[derive(Debug, Clone)]
pub struct PlaceObjectTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Transform matrix (Java `matrix`; fresh ctor
    /// sets `new MATRIX()`).
    pub matrix: Matrix,
    /// Color transform (Java `colorTransform`,
    /// optional tail).
    pub color_transform: Option<Cxform>,
}

impl PlaceObjectTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 4;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PlaceObject";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `matrix = new MATRIX()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            depth: 0,
            matrix: Matrix::default(),
            color_transform: None,
        }
    }

    /// Parts constructor (Java `(SWF, characterId,
    /// depth, matrix, colorTransform)`).
    #[must_use]
    pub fn with_parts(
        tag: Tag,
        character_id: i32,
        depth: i32,
        matrix: Matrix,
        color_transform: Option<Cxform>,
    ) -> Self {
        Self {
            tag,
            character_id,
            depth,
            matrix,
            color_transform,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; color transform read only when
    /// bytes remain).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let depth = sis.read_ui16()?;
        let matrix = sis.read_matrix()?;
        let color_transform = if sis.available() > 0 {
            Some(sis.read_cxform()?)
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            depth,
            matrix,
            color_transform,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.character_id);
    }

    /// Sets the color transform (Java
    /// `setColorTransform`: wraps via
    /// `new CXFORM(colorTransform)`).
    pub fn set_color_transform(&mut self, color_transform: &ColorTransform) {
        self.color_transform = Some(Cxform::from_color_transform(color_transform));
    }

    /// Instance name (Java `getInstanceName`:
    /// always `null` for this variant).
    #[must_use]
    pub const fn instance_name(&self) -> Option<&str> {
        None
    }

    /// Class name (Java `getClassName`: always
    /// `null` for this variant).
    #[must_use]
    pub const fn class_name(&self) -> Option<&str> {
        None
    }
}

impl Default for PlaceObjectTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for PlaceObjectTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for PlaceObjectTag {}

impl DepthTag for PlaceObjectTag {
    fn get_depth(&self) -> i32 {
        self.depth
    }

    fn set_depth(&mut self, depth: i32) {
        self.depth = depth;
    }
}

impl PlaceObjectTypeTag for PlaceObjectTag {
    fn get_place_object_num(&self) -> i32 {
        1
    }

    fn get_matrix(&self) -> Option<&Matrix> {
        Some(&self.matrix)
    }

    fn set_matrix(&mut self, matrix: Matrix) {
        self.matrix = matrix;
    }

    fn get_instance_name(&self) -> Option<&str> {
        self.instance_name()
    }

    fn set_instance_name(&mut self, _name: Option<String>) {
        // Java: not supported for this variant.
    }

    fn get_class_name(&self) -> Option<&str> {
        self.class_name()
    }

    fn set_class_name(&mut self, _class_name: Option<String>) {
        // Java: not supported for this variant.
    }

    fn get_blend_mode(&self) -> i32 {
        0
    }

    fn get_clip_depth(&self) -> i32 {
        -1
    }

    fn cache_as_bitmap(&self) -> bool {
        false
    }

    fn has_image(&self) -> bool {
        false
    }

    fn get_bitmap_cache(&self) -> Option<i32> {
        None
    }

    fn is_visible(&self) -> bool {
        true
    }

    fn get_visible(&self) -> Option<i32> {
        None
    }

    fn flag_move(&self) -> bool {
        false
    }

    fn get_ratio(&self) -> i32 {
        -1
    }

    fn get_filters(&self) -> Option<&Vec<Option<Filter>>> {
        None
    }
}
