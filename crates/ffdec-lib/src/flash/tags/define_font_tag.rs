// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineFontTag`
//! (Java `FontTag`; glyph shapes parsed via
//! offset-table seeks, serialization deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::shape::Shape;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;

/// DefineFont tag (Java `DefineFontTag`).
#[derive(Debug, Clone)]
pub struct DefineFontTag {
    /// Base tag state (Java `FontTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Glyph shapes (Java `glyphShapeTable`).
    pub glyph_shape_table: Vec<Shape>,
    /// Stripped-shapes flag (Java `strippedShapes`,
    /// GFX fonts).
    pub stripped_shapes: bool,
}

impl DefineFontTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 10;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFont";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `FontTag`; empty glyph table).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            font_id: 0,
            glyph_shape_table: Vec::new(),
            stripped_shapes: false,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; offset-table seek shape reads).
    #[allow(
        clippy::too_many_lines,
        reason = "mirrors the upstream readData statement-for-statement"
    )]
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let mut glyph_shape_table: Vec<Shape> = Vec::new();
        let mut stripped_shapes = false;
        if sis.available() > 0 {
            let pos = sis.get_pos();
            let first_offset = sis.read_ui16()?;
            let n_glyphs = first_offset / 2;
            if n_glyphs > 0 {
                let mut offset_table: Vec<i64> = vec![i64::from(first_offset)];
                for _ in 1..n_glyphs {
                    let offset = sis.read_ui16()?;
                    if offset == 0 {
                        stripped_shapes = true;
                        break;
                    }
                    offset_table.push(i64::from(offset));
                }
                if !stripped_shapes {
                    for offset in &offset_table {
                        sis.seek(pos + *offset);
                        glyph_shape_table.push(sis.read_shape(1, false)?);
                    }
                }
            }
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            font_id,
            glyph_shape_table,
            stripped_shapes,
        })
    }
}

impl Default for DefineFontTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFontTag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFontTag {}

impl CharacterTag for DefineFontTag {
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
