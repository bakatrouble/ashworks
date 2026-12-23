// SPDX-License-Identifier: LGPL-3.0-or-later
//! Morph-shape pose interpolation (Java
//! `SHAPERECORD` morph lerp subset).

use crate::xfl::converter::shape::ConvertShapePlanesInputs;
use ash_xfl::TimelineElement;

use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::fill_style::FillStyle;
use ffdec_swf::types::line_style_array::LineStyleArray;
use ffdec_swf::types::matrix::Matrix;
use ffdec_swf::types::shaperecords::shape_record::ShapeRecord;

use super::morph_records::morph_records;
use super::shape_element;
use crate::xfl::converter::context::Converter;
use crate::xfl::converter::shape::convert_shape_planes;
use crate::xfl::converter::shape::matrix_abcd;
use ffdec_swf::numconv::{narrow_f32, round_to_i32};
use ffdec_swf::tags::define_morph_shape_tag::DefineMorphShapeTag;
use ffdec_swf::tags::define_morph_shape2_tag::DefineMorphShape2Tag;
use ffdec_swf::types::focal_gradient::FocalGradient;
use ffdec_swf::types::grad_record::GradRecord;
use ffdec_swf::types::gradient::Gradient;
use ffdec_swf::types::line_style::LineStyle;
use ffdec_swf::types::line_style2::LineStyle2;
use ffdec_swf::types::morph_fill_style::MorphFillGradient;
use ffdec_swf::types::morph_fill_style::MorphFillStyle;
use ffdec_swf::types::morph_line_style_array::MorphLineStyleArray;
use ffdec_swf::types::morph_line_style2::MorphLineStyle2;
use ffdec_swf::types::rgba::Rgba;
use ffdec_swf::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use ffdec_swf::types::shaperecords::straight_edge_record::StraightEdgeRecord;

pub(crate) fn morph_pose(
    tag: &ResolvedTag,
    ratio: i32,
) -> Option<(Vec<ShapeRecord>, Vec<FillStyle>, LineStyleArray, i32)> {
    match tag {
        ResolvedTag::DefineMorphShape(t) => Some((
            morph_records(
                &t.start_edges.shape_records,
                &t.end_edges.shape_records,
                ratio,
            ),
            t.morph_fill_styles
                .fill_styles
                .iter()
                .map(|f| morph_fill_at(f, ratio))
                .collect(),
            morph_lines_v1(t, ratio),
            3,
        )),
        ResolvedTag::DefineMorphShape2(t) => Some((
            morph_records(
                &t.start_edges.shape_records,
                &t.end_edges.shape_records,
                ratio,
            ),
            t.morph_fill_styles
                .fill_styles
                .iter()
                .map(|f| morph_fill_at(f, ratio))
                .collect(),
            morph_second_version_lines(t, ratio),
            4,
        )),
        _ => None,
    }
}

pub(super) fn lerp_i32(start: i32, end: i32, ratio: i32) -> i32 {
    let ratio = ratio.clamp(0, 65535);
    start + (round_to_i32(f64::from(end - start) * f64::from(ratio) / 65535.0))
}

fn lerp_color(start: &Rgba, end: &Rgba, ratio: i32) -> Rgba {
    Rgba {
        red: lerp_i32(start.red, end.red, ratio),
        green: lerp_i32(start.green, end.green, ratio),
        blue: lerp_i32(start.blue, end.blue, ratio),
        alpha: lerp_i32(start.alpha, end.alpha, ratio),
    }
}

fn lerp_matrix(start: &Matrix, end: &Matrix, ratio: i32) -> Matrix {
    let (a1, b1, c1, d1) = matrix_abcd(start);
    let (a2, b2, c2, d2) = matrix_abcd(end);
    let lerp_f = |s: f64, e: f64| -> f32 {
        narrow_f32(s + (e - s) * f64::from(ratio.clamp(0, 65535)) / 65535.0)
    };
    Matrix {
        has_scale: true,
        scale_x: lerp_f(a1, a2),
        scale_y: lerp_f(d1, d2),
        has_rotate: true,
        rotate_skew0: lerp_f(b1, b2),
        rotate_skew1: lerp_f(c1, c2),
        translate_x: lerp_i32(start.translate_x, end.translate_x, ratio),
        translate_y: lerp_i32(start.translate_y, end.translate_y, ratio),
        ..Matrix::default()
    }
}

fn morph_fill_at(f: &MorphFillStyle, ratio: i32) -> FillStyle {
    use ffdec_swf::types::fill_style::FillGradient;
    let gradient = f.gradient.as_ref().map(|g| match g {
        MorphFillGradient::Gradient(mg) => FillGradient::Gradient(Gradient {
            spread_mode: mg.spread_mode,
            interpolation_mode: mg.interpolation_mode,
            gradient_records: mg
                .gradient_records
                .iter()
                .map(|r| GradRecord {
                    ratio: lerp_i32(r.start_ratio, r.end_ratio, ratio),
                    in_shape3: true,
                    color: lerp_color(&r.start_color, &r.end_color, ratio),
                })
                .collect(),
        }),
        MorphFillGradient::Focal(mg) => FillGradient::Focal(FocalGradient {
            spread_mode: mg.spread_mode,
            interpolation_mode: mg.interpolation_mode,
            gradient_records: mg
                .gradient_records
                .iter()
                .map(|r| GradRecord {
                    ratio: lerp_i32(r.start_ratio, r.end_ratio, ratio),
                    in_shape3: true,
                    color: lerp_color(&r.start_color, &r.end_color, ratio),
                })
                .collect(),
            focal_point: mg.start_focal_point
                + (mg.end_focal_point - mg.start_focal_point)
                    * f32::from(u16::try_from(ratio.clamp(0, 65535)).unwrap_or(0))
                    / 65535.0,
        }),
    });
    FillStyle {
        fill_style_type: f.fill_style_type,
        in_shape3: true,
        color: match (&f.start_color, &f.end_color) {
            (Some(s), Some(e)) => Some(lerp_color(s, e, ratio)),
            (Some(s), None) => Some(*s),
            (None, Some(e)) => Some(*e),
            (None, None) => None,
        },
        gradient_matrix: match (&f.start_gradient_matrix, &f.end_gradient_matrix) {
            (Some(s), Some(e)) => Some(lerp_matrix(s, e, ratio)),
            (Some(s), None) => Some(s.clone()),
            (None, Some(e)) => Some(e.clone()),
            (None, None) => None,
        },
        gradient,
        bitmap_id: f.bitmap_id,
        bitmap_matrix: match (&f.start_bitmap_matrix, &f.end_bitmap_matrix) {
            (Some(s), Some(e)) => Some(lerp_matrix(s, e, ratio)),
            (Some(s), None) => Some(s.clone()),
            (None, Some(e)) => Some(e.clone()),
            (None, None) => None,
        },
    }
}

fn morph_lines_v1(t: &DefineMorphShapeTag, ratio: i32) -> LineStyleArray {
    match &t.morph_line_styles {
        MorphLineStyleArray::V1(list) => LineStyleArray::V1(
            list.iter()
                .map(|l| LineStyle {
                    width: lerp_i32(l.start_width, l.end_width, ratio),
                    color: Some(lerp_color(&l.start_color, &l.end_color, ratio)),
                })
                .collect(),
        ),
        MorphLineStyleArray::V2(list) => LineStyleArray::V1(
            list.iter()
                .map(|l| LineStyle {
                    width: lerp_i32(l.start_width, l.end_width, ratio),
                    color: l
                        .start_color
                        .as_ref()
                        .zip(l.end_color.as_ref())
                        .map(|(s, e)| lerp_color(s, e, ratio))
                        .or(l.start_color),
                })
                .collect(),
        ),
    }
}

fn morph_second_version_lines(t: &DefineMorphShape2Tag, ratio: i32) -> LineStyleArray {
    match &t.morph_line_styles {
        MorphLineStyleArray::V2(list) => {
            LineStyleArray::V2(list.iter().map(|l| morph_line2_at(l, ratio)).collect())
        }
        MorphLineStyleArray::V1(list) => LineStyleArray::V2(
            list.iter()
                .map(|l| LineStyle2 {
                    width: lerp_i32(l.start_width, l.end_width, ratio),
                    start_cap_style: 0,
                    join_style: 0,
                    has_fill_flag: false,
                    no_h_scale_flag: false,
                    no_v_scale_flag: false,
                    pixel_hinting_flag: false,
                    reserved: 0,
                    no_close: false,
                    end_cap_style: 0,
                    miter_limit_factor: 3.0,
                    color: Some(lerp_color(&l.start_color, &l.end_color, ratio)),
                    fill_type: None,
                })
                .collect(),
        ),
    }
}

fn morph_line2_at(l: &MorphLineStyle2, ratio: i32) -> LineStyle2 {
    LineStyle2 {
        width: lerp_i32(l.start_width, l.end_width, ratio),
        start_cap_style: l.start_cap_style,
        join_style: l.join_style,
        has_fill_flag: l.has_fill_flag,
        no_h_scale_flag: l.no_h_scale_flag,
        no_v_scale_flag: l.no_v_scale_flag,
        pixel_hinting_flag: l.pixel_hinting_flag,
        reserved: l.reserved,
        no_close: l.no_close,
        end_cap_style: l.end_cap_style,
        miter_limit_factor: l.miter_limit_factor,
        color: l
            .start_color
            .as_ref()
            .zip(l.end_color.as_ref())
            .map(|(s, e)| lerp_color(s, e, ratio))
            .or(l.start_color),
        fill_type: None,
    }
}

pub(super) fn straight_to_curve(sr: &StraightEdgeRecord) -> CurvedEdgeRecord {
    // SHAPERECORD.straightToCurve (Java): control
    // delta is half (integer division), anchor
    // delta is the remainder; deltas are the
    // *effective* straight deltas.
    let dx = sr.delta_x;
    let dy = if sr.general_line_flag || sr.vert_line_flag {
        sr.delta_y
    } else {
        0
    };
    CurvedEdgeRecord {
        num_bits: 0,
        control_delta_x: dx / 2,
        control_delta_y: dy / 2,
        anchor_delta_x: dx - dx / 2,
        anchor_delta_y: dy - dy / 2,
    }
}

pub(super) fn morph_elements(
    converter: &mut Converter<'_>,
    character_id: i32,
    mat: &Matrix,
    ratio: i32,
) -> Vec<TimelineElement> {
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        return Vec::new();
    };
    let Some((records, fills, strokes, shape_num)) = morph_pose(&tag, ratio) else {
        return Vec::new();
    };
    let planes = convert_shape_planes(ConvertShapePlanesInputs {
        converter,
        mat,
        shape_num,
        records: &records,
        fills: &fills,
        strokes: &strokes,
        morphshape: true,
        small: false,
    });
    planes
        .into_iter()
        .map(|plane| shape_element(plane.interior))
        .collect()
}
