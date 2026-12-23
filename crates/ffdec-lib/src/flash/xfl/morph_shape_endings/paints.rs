// SPDX-License-Identifier: LGPL-3.0-or-later
//! Paint extraction for `MorphShapeEndings`
//! (split from the endings module for the
//! file-size cap): per-style paint areas and
//! equality (Java `paints`/`samePaints`,
//! MorphShapeEndings.java:239-338) over the
//! shared shape-export seam.

use std::collections::HashMap;

use crate::flash::math::area::{BezierArea, WindingRule};
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::fill_style::{FillGradient, FillStyle};
use crate::flash::types::line_style::LineStyle;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::line_style2::LineStyle2;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use crate::flash::xfl::shape_paints::export_style_segments;

use super::END_RATIO;

/// One compared paint (Java `Paint`).
#[derive(Debug, Clone)]
pub(super) struct Paint {
    pub(super) style: PaintStyle,
    pub(super) area: BezierArea,
}

/// Paint style tag (Java `Paint.style` is an
/// `Object`: `FILLSTYLE` or `LINESTYLE2`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum PaintStyle {
    Fill(FillStyle),
    Line(LineStyle2),
}

/// Shape number for style dispatch (Java
/// `ShapeTag.getShapeNum`; mirrors
/// `converter::character::shape_num`).
pub(super) fn shape_num_of(tag: &ResolvedTag) -> i32 {
    match tag {
        ResolvedTag::DefineShape2(_) | ResolvedTag::DefineMorphShape2(_) => 2,
        ResolvedTag::DefineShape3(_) => 3,
        ResolvedTag::DefineShape4(_) => 4,
        _ => 1,
    }
}

pub(super) fn shape_tag_shape(tag: &ResolvedTag) -> Option<&ShapeWithStyle> {
    match tag {
        ResolvedTag::DefineShape(t) => Some(&t.shapes),
        ResolvedTag::DefineShape2(t) => Some(&t.shapes),
        ResolvedTag::DefineShape3(t) => Some(&t.shapes),
        ResolvedTag::DefineShape4(t) => Some(&t.shapes),
        _ => None,
    }
}

pub(super) fn is_shape_tag(tag: &ResolvedTag) -> bool {
    shape_tag_shape(tag).is_some()
}

pub(super) fn is_morph_tag(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineMorphShape(_) | ResolvedTag::DefineMorphShape2(_)
    )
}

/// Morph endpoint shape at ratio 65535 with
/// its paints() shape number (Java
/// `getShapeNum() == 1 ? 3: 4`).
fn morph_endpoint(tag: &ResolvedTag) -> Option<(ShapeWithStyle, i32)> {
    let shape_num = if shape_num_of(tag) == 1 { 3 } else { 4 };
    let shape = match tag {
        ResolvedTag::DefineMorphShape(t) => t.get_shape_at_ratio(END_RATIO),
        ResolvedTag::DefineMorphShape2(t) => t.get_shape_at_ratio(END_RATIO),
        _ => return None,
    };
    Some((shape, shape_num))
}

/// Split a shape at new-styles records into
/// style groups (Java `groups`,
/// MorphShapeEndings.java:239-269).
fn groups(shape: &ShapeWithStyle) -> Vec<ShapeWithStyle> {
    let mut result: Vec<ShapeWithStyle> = Vec::new();
    let mut group = shape.clone();
    group.shape_records = Vec::new();
    let (mut x, mut y) = (0_i32, 0_i32);
    for record in &shape.shape_records {
        if let ShapeRecord::StyleChange(style) = record
            && style.state_new_styles
        {
            group
                .shape_records
                .push(ShapeRecord::End(EndShapeRecord::default()));
            result.push(group);
            group = ShapeWithStyle {
                fill_styles: style
                    .fill_styles
                    .clone()
                    .unwrap_or_else(|| shape.fill_styles.clone()),
                line_styles: style
                    .line_styles
                    .clone()
                    .unwrap_or_else(|| shape.line_styles.clone()),
                num_fill_bits: shape.num_fill_bits,
                num_line_bits: shape.num_line_bits,
                shape_records: Vec::new(),
            };
            let mut style = style.clone();
            style.state_new_styles = false;
            style.move_delta_x = record.change_x(x);
            style.move_delta_y = record.change_y(y);
            style.state_move_to = true;
            group.shape_records.push(ShapeRecord::StyleChange(style));
        } else {
            group.shape_records.push(record.clone());
        }
        x = record.change_x(x);
        y = record.change_y(y);
    }
    result.push(group);
    result
}

/// Normalized fill (Java `normalizedFill`:
/// `toShapeNum(4)` + `inShape3`; the port's
/// unconditional RGBA colors and missing
/// `toShapeNum` leave the flag sets).
fn normalized_fill(source: &FillStyle) -> FillStyle {
    let mut result = source.clone();
    result.in_shape3 = true;
    if let Some(gradient) = &mut result.gradient {
        match gradient {
            FillGradient::Gradient(g) => {
                for record in &mut g.gradient_records {
                    record.in_shape3 = true;
                }
            }
            FillGradient::Focal(g) => {
                for record in &mut g.gradient_records {
                    record.in_shape3 = true;
                }
            }
        }
    }
    result
}

/// Java `LINESTYLE.toLineStyle2` (fresh
/// LINESTYLE2 defaults apart from width and
/// color).
fn line_style_to_second_version(style: &LineStyle) -> LineStyle2 {
    LineStyle2 {
        width: style.width,
        color: style.color,
        ..LineStyle2::default()
    }
}

/// Per-style paints of one shape group (Java
/// `paints`, MorphShapeEndings.java:281-308;
/// line areas unstroked — see module doc).
fn paints(shape: &ShapeWithStyle, shape_num: i32) -> Vec<Paint> {
    let mut result: Vec<Paint> = Vec::new();
    for (i, fill) in shape.fill_styles.fill_styles.iter().enumerate() {
        let index = i32::try_from(i).unwrap_or(i32::MAX) + 1;
        let segments = export_style_segments(shape_num, shape, index, true);
        let area = BezierArea::from_path(&segments, WindingRule::EvenOdd);
        let fill = normalized_fill(fill);
        let transparent_solid = fill.fill_style_type == FillStyle::SOLID
            && fill.color.as_ref().is_some_and(|c| c.alpha == 0);
        if !area.is_empty() && !transparent_solid {
            result.push(Paint {
                style: PaintStyle::Fill(fill),
                area,
            });
        }
    }
    let lines: Vec<LineStyle2> = match &shape.line_styles {
        LineStyleArray::V2(v) => v.clone(),
        LineStyleArray::V1(v) => v.iter().map(line_style_to_second_version).collect(),
    };
    for (i, raw) in lines.iter().enumerate() {
        let mut line = raw.clone();
        if line.has_fill_flag {
            if let Some(fill_type) = &line.fill_type {
                line.fill_type = Some(Box::new(normalized_fill(fill_type)));
            }
        } else if line.color.as_ref().is_some_and(|c| c.alpha == 0) {
            continue;
        }
        let index = i32::try_from(i).unwrap_or(i32::MAX) + 1;
        let segments = export_style_segments(shape_num, shape, index, false);
        let area = BezierArea::from_path(&segments, WindingRule::EvenOdd);
        if !area.is_empty() {
            result.push(Paint {
                style: PaintStyle::Line(line),
                area,
            });
        }
    }
    result
}

/// Paint-list equality (Java `samePaints`;
/// tolerance subtract omitted — module doc).
pub(super) fn same_paints(a: &[Paint], b: &[Paint]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for (left, right) in a.iter().zip(b.iter()) {
        if left.style != right.style {
            return false;
        }
        let mut difference = BezierArea::from_area(&left.area);
        difference.exclusive_or(&right.area);
        if !difference.is_empty() {
            return false;
        }
    }
    true
}

/// Paint caches keyed by character id (Java
/// identity maps; ids are unique per SWF).
#[derive(Default)]
pub(super) struct PaintCaches {
    pub(super) shape_paints: HashMap<i32, Vec<Vec<Paint>>>,
    pub(super) morph_paints: HashMap<i32, Vec<Paint>>,
}

pub(super) fn target_paints(caches: &mut PaintCaches, swf: &Swf, shape_id: i32) -> Vec<Vec<Paint>> {
    if let Some(cached) = caches.shape_paints.get(&shape_id) {
        return cached.clone();
    }
    let mut targets: Vec<Vec<Paint>> = Vec::new();
    if let Some(tag) = swf.get_character(shape_id)
        && let Some(shape) = shape_tag_shape(tag)
    {
        let shape_num = shape_num_of(tag);
        for group in groups(shape) {
            targets.push(paints(&group, shape_num));
        }
    }
    caches.shape_paints.insert(shape_id, targets.clone());
    targets
}

pub(super) fn endpoint_paints(caches: &mut PaintCaches, swf: &Swf, morph_id: i32) -> Vec<Paint> {
    if let Some(cached) = caches.morph_paints.get(&morph_id) {
        return cached.clone();
    }
    let mut endpoint: Vec<Paint> = Vec::new();
    if let Some(tag) = swf.get_character(morph_id)
        && let Some((shape, shape_num)) = morph_endpoint(tag)
    {
        endpoint = paints(&shape, shape_num);
    }
    caches.morph_paints.insert(morph_id, endpoint.clone());
    endpoint
}
