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

use ash_xfl::{Matrix2d, ShapeInterior};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::fill_style::FillStyle;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::context::Converter;
use super::shape_styles::{fill_entries, stroke_entries};
use super::shape_walk::{ShapePlaneWalk, WALK_MORPHSHAPE, WALK_SMALL};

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
#[must_use]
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
    let current = ShapeInterior {
        matrix: None,
        fills: fill_entries(converter, mat, fills, shape_num),
        strokes: stroke_entries(converter, mat, strokes, shape_num, small),
        edges: Vec::new(),
    };
    let mut walk = ShapePlaneWalk {
        converter,
        mat,
        shape_num,
        flags: (if morphshape { WALK_MORPHSHAPE } else { 0 })
            | (if small { WALK_SMALL } else { 0 }),
        scale,
        planes: Vec::new(),
        current,
        pending: Vec::new(),
        x: 0.0,
        y: 0.0,
        group_start: (0.0, 0.0),
        last_move: (0.0, 0.0),
        primary_fill: -1,
        secondary_fill: -1,
        stroke: -1,
    };

    for record in records {
        match record {
            ShapeRecord::StyleChange(scr) => walk.process_style_change(scr),
            ShapeRecord::Straight(sr) => walk.process_straight(sr),
            ShapeRecord::Curved(cr) => walk.process_curved(cr),
            ShapeRecord::End(_) => {}
        }
    }
    walk.finish()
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
