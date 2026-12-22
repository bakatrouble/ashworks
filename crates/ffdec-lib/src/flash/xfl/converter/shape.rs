// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shape conversion (Java `convertShape` /
//! `convertShapeLayer` / `convertFillStyle` /
//! `convertLineStyle1` / `convertLineStyle2` /
//! `convertMatrix` / `convertShapeEdge(s)`,
//! `XFLConverter.java:379-715,893-1242`).
//!
//! Deviation (recorded residual):
//! Java runs records through
//! `ShapeFixer`/`MorphShapeFixer` before the
//! walk and separates overlapping/coincident
//! paints via `ShapePaints` gates
//! (XFLConverter.java:980-1013). Both ports
//! have landed but are not
//! consumed here: the fixer returns
//! f64-delta `ShapeRecordAdvanced` lists the
//! Java walk consumes directly, while this
//! walk consumes i32-delta `ShapeRecord`s —
//! wiring needs an advanced-record walk (or
//! a rounding conversion) plus sample round-trip validation. The port converts records
//! directly, keeping the layer-segmentation
//! and edge-grouping logic; shapes needing
//! fixer normalization (switched fill sides,
//! overlapping-edge splits, tiny-loop removal)
//! are a named residual in the port map.

use ash_xfl::{EdgeSegment, Matrix2d, RawAttrs, ShapeEdge, ShapeInterior};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::context::Converter;
use super::shape_styles::{fill_entries, stroke_entries};

pub use super::shape_styles::fill_style_to_kind;
use crate::flash::types::line_style_array::LineStyleArray;

/// Twips per pixel (Java `SWF.unitDivisor`).
pub const UNIT_DIVISOR: f64 = 20.0;

/// Identity matrix (Java `new MATRIX()`).
#[must_use]
pub fn identity_matrix() -> Matrix {
    Matrix::default()
}

/// Matrix components (a, b, c, d) with Java
/// defaults (scale 1, skew 0 when absent).
#[must_use]
pub fn matrix_abcd(matrix: &Matrix) -> (f64, f64, f64, f64) {
    let a = if matrix.has_scale {
        f64::from(matrix.scale_x)
    } else {
        1.0
    };
    let d = if matrix.has_scale {
        f64::from(matrix.scale_y)
    } else {
        1.0
    };
    let b = if matrix.has_rotate {
        f64::from(matrix.rotate_skew0)
    } else {
        0.0
    };
    let c = if matrix.has_rotate {
        f64::from(matrix.rotate_skew1)
    } else {
        0.0
    };
    (a, b, c, d)
}

/// Convert a SWF matrix to flex-xfl `Matrix2d`
/// (Java `convertMatrix`,
/// `XFLConverter.java:689-713`: tx/ty in px).
#[must_use]
pub fn matrix_to_2d(matrix: &Matrix) -> Matrix2d {
    let (a, b, c, d) = matrix_abcd(matrix);
    Matrix2d {
        a,
        b,
        c,
        d,
        tx: f64::from(matrix.translate_x) / UNIT_DIVISOR,
        ty: f64::from(matrix.translate_y) / UNIT_DIVISOR,
    }
}

/// Compose `outer ∘ inner` (Java
/// `new Matrix(outer).concatenate(new Matrix(inner))`:
/// inner applies first).
#[must_use]
pub fn compose_matrices(outer: &Matrix, inner: &Matrix) -> Matrix2d {
    let (a1, b1, c1, d1) = matrix_abcd(outer);
    let (a2, b2, c2, d2) = matrix_abcd(inner);
    Matrix2d {
        a: a1 * a2 + c1 * b2,
        b: b1 * a2 + d1 * b2,
        c: a1 * c2 + c1 * d2,
        d: b1 * c2 + d1 * d2,
        tx: (a1 * f64::from(inner.translate_x)
            + c1 * f64::from(inner.translate_y)
            + f64::from(outer.translate_x))
            / UNIT_DIVISOR,
        ty: (b1 * f64::from(inner.translate_x)
            + d1 * f64::from(inner.translate_y)
            + f64::from(outer.translate_y))
            / UNIT_DIVISOR,
    }
}

/// Transform an absolute twip point (Java
/// `new Matrix(mat).transform(p)`; result kept
/// in twips for XFL edges).
#[must_use]
pub fn transform_point(matrix: &Matrix, x: f64, y: f64) -> (f64, f64) {
    let (aa, bb, cc, dd) = matrix_abcd(matrix);
    (
        aa * x + cc * y + f64::from(matrix.translate_x),
        bb * x + dd * y + f64::from(matrix.translate_y),
    )
}

/// One converted shape plane (Java one
/// `DOMShape` string in a `convertShapeLayer`
/// result list).
#[derive(Debug, Clone, Default)]
pub struct ShapePlane {
    /// Typed interior.
    pub interior: ShapeInterior,
}

/// Arguments for [`convert_shape_planes`].
pub struct ConvertShapePlanesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub converter: &'a2 mut Converter<'a1>,
    pub mat: &'a3 Matrix,
    pub shape_num: i32,
    pub records: &'a4 [ShapeRecord],
    pub fills: &'a5 [FillStyle],
    pub strokes: &'a6 LineStyleArray,
    pub morphshape: bool,
    pub small: bool,
}

/// Convert shape records into shape planes
/// (Java `convertShapeLayer` segmentation,
/// `XFLConverter.java:970-1225`, direct-record
/// deviation documented at module level).
#[expect(
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    reason = "convertShapeLayer segmentation loop"
)]
pub fn convert_shape_planes(
    args: ConvertShapePlanesArgs<'_, '_, '_, '_, '_, '_>,
) -> Vec<ShapePlane> {
    let ConvertShapePlanesArgs {
        converter,
        mat,
        shape_num,
        records,
        fills,
        strokes,
        morphshape,
        small,
    } = args;
    let scale = if small { UNIT_DIVISOR } else { 1.0 };
    let mut planes: Vec<ShapePlane> = Vec::new();
    let mut current = ShapeInterior {
        matrix: None,
        fills: fill_entries(converter, mat, fills, shape_num),
        strokes: stroke_entries(converter, mat, strokes, shape_num, small),
        edges: Vec::new(),
    };
    let mut has_edge = false;
    let mut pending: Vec<EdgeSegment> = Vec::new();
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;
    let mut group_start = (0.0_f64, 0.0_f64);
    let mut last_move = (0.0_f64, 0.0_f64);
    let mut group_has_move = false;
    let (mut primary_fill, mut secondary_fill, mut stroke) = (-1_i32, -1_i32, -1_i32);

    let flush = |pending: &mut Vec<EdgeSegment>,
                 current: &mut ShapeInterior,
                 has_edge: &mut bool,
                 first_style: i32,
                 second_style: i32,
                 stroke_idx: i32,
                 needs_move: bool,
                 prefix: (f64, f64),
                 close: bool,
                 close_point: (f64, f64)| {
        if pending.is_empty() || !(first_style > 0 || second_style > 0 || stroke_idx > 0) {
            pending.clear();
            return;
        }
        let mut segments: Vec<EdgeSegment> = Vec::new();
        if needs_move {
            segments.push(EdgeSegment::MoveTo(prefix.0, prefix.1));
        }
        // Stroke-only duplicate suppression
        // (XFLConverter.java:469-479 #2031).
        let stroke_only = first_style == 0 && second_style == 0 && stroke_idx != 0;
        for segment in pending.drain(..) {
            if stroke_only && segments.contains(&segment) {
                continue;
            }
            segments.push(segment);
        }
        if close {
            segments.push(EdgeSegment::LineTo(close_point.0, close_point.1));
        }
        current.edges.push(ShapeEdge {
            fill_style_0: u16::try_from(first_style.max(0)).unwrap_or(u16::MAX),
            fill_style_1: u16::try_from(second_style.max(0)).unwrap_or(u16::MAX),
            stroke_style: u16::try_from(stroke_idx.max(0)).unwrap_or(u16::MAX),
            segments,
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: RawAttrs::new(),
        });
        *has_edge = true;
    };

    for record in records {
        match record {
            ShapeRecord::StyleChange(scr) => {
                if scr.state_new_styles {
                    let close = morphshape
                        && (primary_fill > 0 || secondary_fill > 0)
                        && (last_move.0 != x || last_move.1 != y);
                    let close_point =
                        transform_point(mat, last_move.0 * scale, last_move.1 * scale);
                    let needs_move = !pending.is_empty() && !group_has_move;
                    flush(
                        &mut pending,
                        &mut current,
                        &mut has_edge,
                        primary_fill,
                        secondary_fill,
                        stroke,
                        needs_move,
                        (group_start.0 * scale, group_start.1 * scale),
                        close,
                        close_point,
                    );
                    group_has_move = false;
                    if has_edge || !current.edges.is_empty() {
                        planes.push(ShapePlane {
                            interior: std::mem::take(&mut current),
                        });
                    }
                    has_edge = false;
                    let new_fills = scr
                        .fill_styles
                        .as_ref()
                        .map_or_else(Vec::new, |f| f.fill_styles.clone());
                    let new_strokes = scr.line_styles.clone();
                    current = ShapeInterior {
                        matrix: None,
                        fills: fill_entries(converter, mat, &new_fills, shape_num),
                        strokes: new_strokes.as_ref().map_or_else(Vec::new, |s| {
                            stroke_entries(converter, mat, s, shape_num, small)
                        }),
                        edges: Vec::new(),
                    };
                    primary_fill = -1;
                    secondary_fill = -1;
                    stroke = -1;
                    group_start = (x, y);
                }
                if !pending.is_empty() {
                    let close = morphshape
                        && (primary_fill > 0 || secondary_fill > 0)
                        && (last_move.0 != x || last_move.1 != y);
                    let close_point =
                        transform_point(mat, last_move.0 * scale, last_move.1 * scale);
                    let needs_move = !group_has_move;
                    flush(
                        &mut pending,
                        &mut current,
                        &mut has_edge,
                        primary_fill,
                        secondary_fill,
                        stroke,
                        needs_move,
                        (group_start.0 * scale, group_start.1 * scale),
                        close,
                        close_point,
                    );
                    group_has_move = false;
                    group_start = (x, y);
                }
                if scr.state_fill_style0 {
                    primary_fill = scr.fill_style0;
                }
                if scr.state_fill_style1 {
                    secondary_fill = scr.fill_style1;
                }
                if scr.state_line_style {
                    stroke = scr.line_style;
                }
                if scr.state_move_to {
                    x = f64::from(scr.move_delta_x);
                    y = f64::from(scr.move_delta_y);
                    last_move = (x, y);
                    let (tx, ty) = transform_point(mat, x * scale, y * scale);
                    group_has_move = true;
                    pending.push(EdgeSegment::MoveTo(tx, ty));
                }
            }
            ShapeRecord::Straight(sr) => {
                let nx = f64::from(sr.change_x(x.round() as i32));
                let ny = f64::from(sr.change_y(y.round() as i32));
                let (tx, ty) = transform_point(mat, nx * scale, ny * scale);
                pending.push(EdgeSegment::LineTo(tx, ty));
                x = nx;
                y = ny;
            }
            ShapeRecord::Curved(cr) => {
                let control = (
                    x + f64::from(cr.control_delta_x),
                    y + f64::from(cr.control_delta_y),
                );
                let anchor = (
                    control.0 + f64::from(cr.anchor_delta_x),
                    control.1 + f64::from(cr.anchor_delta_y),
                );
                let (tcx, tcy) = transform_point(mat, control.0 * scale, control.1 * scale);
                let (tax, tay) = transform_point(mat, anchor.0 * scale, anchor.1 * scale);
                pending.push(EdgeSegment::CurveTo(tcx, tcy, tax, tay));
                x = anchor.0;
                y = anchor.1;
            }
            ShapeRecord::End(_) => {}
        }
    }
    let close = morphshape
        && (primary_fill > 0 || secondary_fill > 0)
        && (last_move.0 != x || last_move.1 != y);
    let close_point = transform_point(mat, last_move.0 * scale, last_move.1 * scale);
    let needs_move = !pending.is_empty() && !group_has_move;
    flush(
        &mut pending,
        &mut current,
        &mut has_edge,
        primary_fill,
        secondary_fill,
        stroke,
        needs_move,
        (group_start.0 * scale, group_start.1 * scale),
        close,
        close_point,
    );
    if has_edge || !current.edges.is_empty() {
        planes.push(ShapePlane { interior: current });
    }
    planes
}

/// Shape with style payload of a shape tag
/// (Java `ShapeTag.getShapes()` parts).
#[must_use]
pub fn shape_parts(
    tag: &ResolvedTag,
) -> Option<(Vec<ShapeRecord>, Vec<FillStyle>, LineStyleArray)> {
    match tag {
        ResolvedTag::DefineShape(t) => Some((
            t.shapes.shape_records.clone(),
            t.shapes.fill_styles.fill_styles.clone(),
            t.shapes.line_styles.clone(),
        )),
        ResolvedTag::DefineShape2(t) => Some((
            t.shapes.shape_records.clone(),
            t.shapes.fill_styles.fill_styles.clone(),
            t.shapes.line_styles.clone(),
        )),
        ResolvedTag::DefineShape3(t) => Some((
            t.shapes.shape_records.clone(),
            t.shapes.fill_styles.fill_styles.clone(),
            t.shapes.line_styles.clone(),
        )),
        ResolvedTag::DefineShape4(t) => Some((
            t.shapes.shape_records.clone(),
            t.shapes.fill_styles.fill_styles.clone(),
            t.shapes.line_styles.clone(),
        )),
        _ => None,
    }
}
