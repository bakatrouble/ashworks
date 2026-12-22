// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: shape + morph-shape
//! family (Java per-tag writers; citations
//! inline).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_morph_shape_tag::DefineMorphShapeTag;
use crate::flash::tags::define_morph_shape2_tag::DefineMorphShape2Tag;
use crate::flash::tags::define_shape_tag::DefineShapeTag;
use crate::flash::tags::define_shape2_tag::DefineShape2Tag;
use crate::flash::tags::define_shape3_tag::DefineShape3Tag;
use crate::flash::tags::define_shape4_tag::DefineShape4Tag;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape_with_style::ShapeWithStyle;

/// DefineShapeTag.getData (:77, shapeNum 1).
pub fn write_define_shape(tag: &DefineShapeTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_shape_tag(tag.shape_id, &tag.shape_bounds, &tag.shapes, 1, sos)
}

/// DefineShape2Tag.getData (:78, shapeNum 2).
pub fn write_define_shape2(
    tag: &DefineShape2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_shape_tag(tag.shape_id, &tag.shape_bounds, &tag.shapes, 2, sos)
}

/// DefineShape3Tag.getData (:77, shapeNum 3).
pub fn write_define_shape3(
    tag: &DefineShape3Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_shape_tag(tag.shape_id, &tag.shape_bounds, &tag.shapes, 3, sos)
}

/// DefineShape4Tag.getData (:101, shapeNum 4).
pub fn write_define_shape4(
    tag: &DefineShape4Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.shape_id)?;
    sos.write_rect(&tag.shape_bounds)?;
    sos.write_rect(&tag.edge_bounds)?;
    sos.write_ub(5, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.uses_fill_winding_rule).into())?;
    sos.write_ub(1, i32::from(tag.uses_non_scaling_strokes).into())?;
    sos.write_ub(1, i32::from(tag.uses_scaling_strokes).into())?;
    sos.write_shape_with_style(&tag.shapes, 4)
}

fn write_shape_tag(
    shape_id: i32,
    shape_bounds: &Rect,
    shapes: &ShapeWithStyle,
    shape_num: i32,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(shape_id)?;
    sos.write_rect(shape_bounds)?;
    sos.write_shape_with_style(shapes, shape_num)
}

/// DefineMorphShapeTag.getData (:98). The
/// start-styles prefix is length-prefixed like
/// upstream (scratch stream + UI32 length).
pub fn write_define_morph_shape(
    tag: &DefineMorphShapeTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_rect(&tag.start_bounds)?;
    sos.write_rect(&tag.end_bounds)?;
    let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
    scratch.write_morph_fill_style_array(&tag.morph_fill_styles, 1)?;
    scratch.write_morph_line_style_array(&tag.morph_line_styles, 1)?;
    scratch.write_shape(&tag.start_edges, 1)?;
    let prefix = scratch.finish();
    sos.write_ui32(i64::try_from(prefix.len()).unwrap_or(i64::MAX))?;
    sos.write_bytes(&prefix);
    sos.write_shape(&tag.end_edges, 1)
}

/// DefineMorphShape2Tag.getData (:122).
pub fn write_define_morph_shape2(
    tag: &DefineMorphShape2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_rect(&tag.start_bounds)?;
    sos.write_rect(&tag.end_bounds)?;
    sos.write_rect(&tag.start_edge_bounds)?;
    sos.write_rect(&tag.end_edge_bounds)?;
    sos.write_ub(6, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.uses_non_scaling_strokes).into())?;
    sos.write_ub(1, i32::from(tag.uses_scaling_strokes).into())?;
    let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
    scratch.write_morph_fill_style_array(&tag.morph_fill_styles, 2)?;
    scratch.write_morph_line_style_array(&tag.morph_line_styles, 2)?;
    scratch.write_shape(&tag.start_edges, 2)?;
    let prefix = scratch.finish();
    sos.write_ui32(i64::try_from(prefix.len()).unwrap_or(i64::MAX))?;
    sos.write_bytes(&prefix);
    sos.write_shape(&tag.end_edges, 2)
}
