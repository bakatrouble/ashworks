// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineMorphShapeTag`
//! (Java `MorphShapeTag`; lazy capture and
//! serialization deferred — edges always parsed).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::morph_fill_style::MorphFillStyle;
use crate::flash::types::morph_fill_style_array::MorphFillStyleArray;
use crate::flash::types::morph_line_style_array::MorphLineStyleArray;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape::Shape;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use crate::flash::types::shape_with_style::ShapeWithStyle;

/// DefineMorphShape tag (Java `DefineMorphShapeTag`).
#[derive(Debug, Clone)]
pub struct DefineMorphShapeTag {
    /// Base tag state (Java `MorphShapeTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Start bounds (Java `startBounds`).
    pub start_bounds: Rect,
    /// End bounds (Java `endBounds`).
    pub end_bounds: Rect,
    /// Morph fill styles (Java `morphFillStyles`).
    pub morph_fill_styles: MorphFillStyleArray,
    /// Morph line styles (Java `morphLineStyles`).
    pub morph_line_styles: MorphLineStyleArray,
    /// Start edges (Java `startEdges`).
    pub start_edges: Shape,
    /// End edges (Java `endEdges`).
    pub end_edges: Shape,
}

impl DefineMorphShapeTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 46;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineMorphShape";
    /// Morph shape number (Java `getMorphShapeNum`).
    pub const MORPH_SHAPE_NUM: i32 = 1;

    /// Fresh tag (Java `(SWF)` constructor via
    /// `MorphShapeTag`; default bounds/edges).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            start_bounds: Rect::default(),
            end_bounds: Rect::default(),
            morph_fill_styles: MorphFillStyleArray::default(),
            morph_line_styles: MorphLineStyleArray::V1(Vec::new()),
            start_edges: Shape::default(),
            end_edges: Shape::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor, non-lazy branch; end edges are
    /// read at the offset position via seek).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let start_bounds = sis.read_rect()?;
        let end_bounds = sis.read_rect()?;
        let offset = sis.read_ui32()?;
        let edges_pos = sis.get_pos() + offset;
        let morph_fill_styles = sis.read_morph_fill_style_array()?;
        let morph_line_styles = sis.read_morph_line_style_array(Self::MORPH_SHAPE_NUM)?;
        let start_edges = sis.read_shape(Self::MORPH_SHAPE_NUM, true)?;
        sis.seek(edges_pos);
        let end_edges = sis.read_shape(Self::MORPH_SHAPE_NUM, true)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            start_bounds,
            end_bounds,
            morph_fill_styles,
            morph_line_styles,
            start_edges,
            end_edges,
        })
    }

    /// Shape at a ratio (Java `MorphShapeTag`
    /// `getShapeAtRatio`, MorphShapeTag.java:284).
    #[must_use]
    pub fn get_shape_at_ratio(&self, ratio: i32) -> ShapeWithStyle {
        super::base::morph_shape_tag::get_shape_at_ratio(
            &self.morph_fill_styles,
            &self.morph_line_styles,
            Self::MORPH_SHAPE_NUM,
            &self.start_edges,
            &self.end_edges,
            ratio,
        )
    }

    /// Shape tag at a ratio (Java
    /// `DefineMorphShapeTag.getShapeTagAtRatio`
    /// :119-125: a fresh DefineShape3Tag with the
    /// interpolated shapes, bounds updated; the
    /// Java `setTimelined(swf)` back-ref is not
    /// modeled).
    #[must_use]
    pub fn get_shape_tag_at_ratio(&self, ratio: i32) -> super::define_shape3_tag::DefineShape3Tag {
        let mut ret = super::define_shape3_tag::DefineShape3Tag::new();
        ret.shapes = self.get_shape_at_ratio(ratio);
        ret.update_bounds();
        ret
    }

    /// Start shape tag (Java
    /// `MorphShapeTag.getStartShapeTag`,
    /// MorphShapeTag.java:267-269).
    #[must_use]
    pub fn get_start_shape_tag(&self) -> super::define_shape3_tag::DefineShape3Tag {
        self.get_shape_tag_at_ratio(0)
    }

    /// End shape tag (Java
    /// `MorphShapeTag.getEndShapeTag`,
    /// MorphShapeTag.java:275-277).
    #[must_use]
    pub fn get_end_shape_tag(&self) -> super::define_shape3_tag::DefineShape3Tag {
        self.get_shape_tag_at_ratio(super::base::morph_shape_tag::MAX_RATIO)
    }

    /// Shape number (Java `getShapeNum` returns
    /// 1, DefineMorphShapeTag.java:114-116).
    #[must_use]
    pub const fn get_shape_num(&self) -> i32 {
        1
    }

    /// Recomputes start bounds from the start
    /// edges (Java `MorphShapeTag.updateStartBounds`,
    /// MorphShapeTag.java:476-478; shapeNum 1 uses
    /// bounds shape 3).
    pub fn update_start_bounds(&mut self) {
        let line_styles = self.morph_line_styles.get_start_line_styles(1);
        self.start_bounds =
            ShapeRecord::get_bounds(&self.start_edges.shape_records, &line_styles, 3, false);
    }

    /// Recomputes end bounds from the end edges
    /// (Java `MorphShapeTag.updateEndBounds`,
    /// MorphShapeTag.java:483-485).
    pub fn update_end_bounds(&mut self) {
        let line_styles = self.morph_line_styles.get_end_line_styles(1);
        self.end_bounds =
            ShapeRecord::get_bounds(&self.end_edges.shape_records, &line_styles, 3, false);
    }

    /// Recomputes both bounds (Java
    /// `MorphShapeTag.updateBounds`,
    /// MorphShapeTag.java:490-493).
    pub fn update_bounds(&mut self) {
        self.update_start_bounds();
        self.update_end_bounds();
    }

    /// Needed characters (Java `MorphShapeTag`:
    /// morph fill bitmap ids — documented core).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        for fill in &self.morph_fill_styles.fill_styles {
            if is_bitmap_fill(fill.fill_style_type) && fill.bitmap_id != 0 {
                needed.insert(fill.bitmap_id);
            }
        }
    }
}

/// Bitmap fill types (Java `MORPHFILLSTYLE` checks).
#[must_use]
pub const fn is_bitmap_fill(fill_style_type: i32) -> bool {
    fill_style_type == MorphFillStyle::REPEATING_BITMAP
        || fill_style_type == MorphFillStyle::CLIPPED_BITMAP
        || fill_style_type == MorphFillStyle::NON_SMOOTHED_REPEATING_BITMAP
        || fill_style_type == MorphFillStyle::NON_SMOOTHED_CLIPPED_BITMAP
}

impl Default for DefineMorphShapeTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineMorphShapeTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineMorphShapeTag {}

impl CharacterTag for DefineMorphShapeTag {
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
