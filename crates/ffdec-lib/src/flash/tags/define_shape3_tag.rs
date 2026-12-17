// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineShape3Tag`
//! (Java `ShapeTag`; lazy shape-data capture
//! deferred — shapes are always parsed here,
//! documented deviation from the Java `lazy`
//! branch).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;

/// DefineShape3 tag (Java `DefineShape3Tag`).
#[derive(Debug, Clone)]
pub struct DefineShape3Tag {
    /// Base tag state (Java `ShapeTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Shape id (Java `ShapeTag.shapeId`).
    pub shape_id: i32,
    /// Shape bounds (Java `ShapeTag.shapeBounds`).
    pub shape_bounds: Rect,
    /// Shapes payload (Java `ShapeTag.shapes`).
    pub shapes: ShapeWithStyle,
}

impl DefineShape3Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 32;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineShape3";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `ShapeTag`; default bounds/shapes).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            shape_id: 0,
            shape_bounds: Rect::default(),
            shapes: ShapeWithStyle::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor, non-lazy branch).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let shape_id = sis.read_ui16()?;
        let shape_bounds = sis.read_rect()?;
        let shapes = sis.read_shape_with_style(3, false)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            shape_id,
            shape_bounds,
            shapes,
        })
    }

    /// Shape number (Java `getShapeNum` returns
    /// 3, DefineShape3Tag.java:84-86).
    #[must_use]
    pub const fn get_shape_num(&self) -> i32 {
        3
    }

    /// Needed characters (Java `ShapeTag` ->
    /// `SHAPEWITHSTYLE`: fill/line bitmap ids;
    /// style-change new-array bitmaps are not
    /// scanned — documented core).
    pub fn get_needed_characters(&self, needed: &mut HashSet<i32>) {
        for fill in &self.shapes.fill_styles.fill_styles {
            if (fill.fill_style_type
                == crate::flash::types::fill_style::FillStyle::REPEATING_BITMAP
                || fill.fill_style_type
                    == crate::flash::types::fill_style::FillStyle::CLIPPED_BITMAP
                || fill.fill_style_type
                    == crate::flash::types::fill_style::FillStyle::NON_SMOOTHED_REPEATING_BITMAP
                || fill.fill_style_type
                    == crate::flash::types::fill_style::FillStyle::NON_SMOOTHED_CLIPPED_BITMAP)
                && fill.bitmap_id != 0
            {
                needed.insert(fill.bitmap_id);
            }
        }
        if let crate::flash::types::line_style_array::LineStyleArray::V2(styles) =
            &self.shapes.line_styles
        {
            for style in styles {
                if let Some(fill) = &style.fill_type
                    && fill.bitmap_id != 0
                {
                    needed.insert(fill.bitmap_id);
                }
            }
        }
    }

    /// Recomputes shape bounds from the records
    /// (Java `ShapeTag.updateBounds`,
    /// ShapeTag.java:342-345; the Java
    /// `clearCachedOutline` has no port cache).
    pub fn update_bounds(&mut self) {
        self.shape_bounds = ShapeRecord::get_bounds(
            &self.shapes.shape_records,
            &self.shapes.line_styles,
            3,
            false,
        );
    }

    /// Shape records (Java `ShapeTag.shapes`
    /// records accessor convenience).
    #[must_use]
    pub fn shape_records(&self) -> &Vec<ShapeRecord> {
        &self.shapes.shape_records
    }
}

impl Default for DefineShape3Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineShape3Tag {
    fn get_character_id(&self) -> i32 {
        self.shape_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.shape_id = character_id;
    }
}

impl CharacterIdTag for DefineShape3Tag {}

impl CharacterTag for DefineShape3Tag {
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
