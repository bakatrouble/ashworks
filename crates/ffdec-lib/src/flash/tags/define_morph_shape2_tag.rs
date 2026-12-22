// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineMorphShape2Tag`
//! (v2: edge bounds + stroke flags header,
//! LINESTYLE2 morphs).
//! (Java `MorphShapeTag`; lazy capture and
//! serialization deferred — edges always parsed).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::line_style_array::LineStyleArray;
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

/// DefineMorphShape2 tag (Java `DefineMorphShape2Tag`).
#[derive(Debug, Clone)]
pub struct DefineMorphShape2Tag {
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
    /// Start edge bounds (Java `startEdgeBounds`).
    pub start_edge_bounds: Rect,
    /// End edge bounds (Java `endEdgeBounds`).
    pub end_edge_bounds: Rect,
    /// Reserved UB[6] (Java `reserved`).
    pub reserved: i32,
    /// Uses non-scaling strokes (Java
    /// `usesNonScalingStrokes`).
    pub uses_non_scaling_strokes: bool,
    /// Uses scaling strokes (Java
    /// `usesScalingStrokes`).
    pub uses_scaling_strokes: bool,
    /// Morph fill styles (Java `morphFillStyles`).
    pub morph_fill_styles: MorphFillStyleArray,
    /// Morph line styles (Java `morphLineStyles`).
    pub morph_line_styles: MorphLineStyleArray,
    /// Start edges (Java `startEdges`).
    pub start_edges: Shape,
    /// End edges (Java `endEdges`).
    pub end_edges: Shape,
}

impl DefineMorphShape2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 84;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineMorphShape2";
    /// Morph shape number (Java `getMorphShapeNum`).
    pub const MORPH_SHAPE_NUM: i32 = 2;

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
            start_edge_bounds: Rect::default(),
            end_edge_bounds: Rect::default(),
            reserved: 0,
            uses_non_scaling_strokes: false,
            uses_scaling_strokes: false,
            morph_fill_styles: MorphFillStyleArray::default(),
            morph_line_styles: MorphLineStyleArray::V2(Vec::new()),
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
        let start_edge_bounds = sis.read_rect()?;
        let end_edge_bounds = sis.read_rect()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the UB[6] reserved long"
        )]
        let reserved = sis.read_ub(6)? as i32;
        let uses_non_scaling_strokes = sis.read_ub(1)? == 1;
        let uses_scaling_strokes = sis.read_ub(1)? == 1;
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
            start_edge_bounds,
            end_edge_bounds,
            reserved,
            uses_non_scaling_strokes,
            uses_scaling_strokes,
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
    /// `DefineMorphShape2Tag.getShapeTagAtRatio`
    /// :160-168: a fresh DefineShape4Tag carrying
    /// the stroke flags, bounds updated; the
    /// Java `setTimelined(swf)` back-ref is not
    /// modeled).
    #[must_use]
    pub fn get_shape_tag_at_ratio(&self, ratio: i32) -> super::define_shape4_tag::DefineShape4Tag {
        let mut ret = super::define_shape4_tag::DefineShape4Tag::new();
        ret.uses_non_scaling_strokes = self.uses_non_scaling_strokes;
        ret.uses_scaling_strokes = self.uses_scaling_strokes;
        ret.shapes = self.get_shape_at_ratio(ratio);
        ret.update_bounds();
        ret
    }

    /// Start shape tag (Java
    /// `MorphShapeTag.getStartShapeTag`,
    /// MorphShapeTag.java:267-269).
    #[must_use]
    pub fn get_start_shape_tag(&self) -> super::define_shape4_tag::DefineShape4Tag {
        self.get_shape_tag_at_ratio(0)
    }

    /// End shape tag (Java
    /// `MorphShapeTag.getEndShapeTag`,
    /// MorphShapeTag.java:275-277).
    #[must_use]
    pub fn get_end_shape_tag(&self) -> super::define_shape4_tag::DefineShape4Tag {
        self.get_shape_tag_at_ratio(super::base::morph_shape_tag::MAX_RATIO)
    }

    /// Shape number (Java `getShapeNum` returns
    /// 2, DefineMorphShape2Tag.java:143-145).
    #[must_use]
    pub const fn get_shape_num(&self) -> i32 {
        2
    }

    /// Recomputes start bounds + edge bounds
    /// (Java `MorphShapeTag.updateStartBounds`
    /// MorphShapeTag.java:476-478 via
    /// `DefineMorphShape2Tag.updateStartBounds`
    /// :148-151: bounds shape 4, edge bounds with
    /// null line styles — port passes an empty
    /// array, which the bounds walk only reads
    /// when expanding stroke width, skipped for
    /// edge bounds).
    pub fn update_start_bounds(&mut self) {
        let line_styles = self.morph_line_styles.get_start_line_styles(2);
        self.start_bounds =
            ShapeRecord::get_bounds(&self.start_edges.shape_records, &line_styles, 4, false);
        self.start_edge_bounds = ShapeRecord::get_bounds(
            &self.start_edges.shape_records,
            &LineStyleArray::V1(Vec::new()),
            4,
            true,
        );
    }

    /// Recomputes end bounds + edge bounds
    /// (Java `DefineMorphShape2Tag.updateEndBounds`
    /// :154-157).
    pub fn update_end_bounds(&mut self) {
        let line_styles = self.morph_line_styles.get_end_line_styles(2);
        self.end_bounds =
            ShapeRecord::get_bounds(&self.end_edges.shape_records, &line_styles, 4, false);
        self.end_edge_bounds = ShapeRecord::get_bounds(
            &self.end_edges.shape_records,
            &LineStyleArray::V1(Vec::new()),
            4,
            true,
        );
    }

    /// Recomputes both bounds (Java
    /// `MorphShapeTag.updateBounds` via the v2
    /// overrides above).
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

impl Default for DefineMorphShape2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineMorphShape2Tag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineMorphShape2Tag {}

impl CharacterTag for DefineMorphShape2Tag {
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
