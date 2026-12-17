// SPDX-License-Identifier: LGPL-3.0-or-later
//! Morph shape-tween sampling (Java
//! `MorphShapeTween.Sample` / `sample` /
//! `contour` / `hintStart`, lines 52-178 and
//! 180-324), ported onto the resolved-tag
//! model: single-contour morph poses become
//! rotatable curve lists reusable as shape
//! tween endpoints.
//!
//! Deviations (documented): Java contour area
//! uses AWT `Path2D` flattened at 0.5 plus
//! `BezierArea` contour counting; the port
//! flattens quadratics at flatness 0.5 twips
//! and shoelaces (single subpath by
//! construction after the continuity checks).
//! Styles come from the converted pose
//! element's shape interior instead of XML
//! `<fills>`/`<strokes>` extraction.

use flex_xfl::{FillStyleEntry, StrokeStyleEntry, TimelineElement};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::converter::context::Converter;
use super::converter::shape::matrix_abcd;
use super::morph_contour::contour;

/// One contour curve (Java `MorphShapeTween.Curve`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Curve {
    /// Start x (twips).
    pub x: i32,
    /// Start y (twips).
    pub y: i32,
    /// Control x (twips; straight midpoint for lines).
    pub cx: i32,
    /// Control y (twips).
    pub cy: i32,
    /// End x (twips).
    pub ex: i32,
    /// End y (twips).
    pub ey: i32,
    /// Straight edge.
    pub line: bool,
    /// Fill side active.
    pub fill: bool,
    /// Stroke side active.
    pub stroke: bool,
}

/// Sampled morph pose (Java `Sample`).
#[derive(Debug, Clone, PartialEq)]
pub struct MorphSample {
    /// Morph character id.
    pub character_id: i32,
    /// Placement ratio (0..=65535 effective).
    pub ratio: i32,
    /// Placement translate x (twips).
    pub tx: i32,
    /// Placement translate y (twips).
    pub ty: i32,
    /// Rotated pose curves.
    pub curves: Vec<Curve>,
    /// Styles equality key (pose fills/strokes).
    pub styles_key: String,
    /// Pose carries fills.
    pub fill: bool,
    /// Pose carries strokes.
    pub stroke: bool,
    /// Pose fill entries (first plane).
    pub fills: Vec<FillStyleEntry>,
    /// Pose stroke entries (first plane).
    pub strokes: Vec<StrokeStyleEntry>,
}

fn morph_fill_count(converter: &Converter<'_>, character_id: i32) -> Option<usize> {
    match converter.swf.get_character(character_id)? {
        ResolvedTag::DefineMorphShape(t) => Some(t.morph_fill_styles.fill_styles.len()),
        ResolvedTag::DefineMorphShape2(t) => Some(t.morph_fill_styles.fill_styles.len()),
        _ => None,
    }
}

/// Sample a morph pose (Java `sample`, lines
/// 116-152). `pose_elements` are the already
/// converted depth elements for this frame.
#[must_use]
pub fn sample(
    converter: &Converter<'_>,
    character_id: i32,
    ratio: i32,
    matrix: &Matrix,
    pose_elements: &[TimelineElement],
) -> Option<MorphSample> {
    let effective_ratio = ratio.clamp(0, 65535);
    // Keep independently painted fills and
    // transforming placements on the sampled
    // pose path; a single paint can also tween
    // its styles.
    let (aa, bb, cc, dd) = matrix_abcd(matrix);
    if (aa, bb, cc, dd) != (1.0, 0.0, 0.0, 1.0) {
        return None;
    }
    if morph_fill_count(converter, character_id)? > 1 {
        return None;
    }
    let tag = converter.swf.get_character(character_id)?;
    let pose_at = |r: i32| -> Option<(Vec<ShapeRecord>, usize)> {
        let (records, _fills, lines, _num) =
            crate::flash::xfl::converter::timeline::morph_pose(tag, r)?;
        let line_count = match &lines {
            LineStyleArray::V1(v) => v.len(),
            LineStyleArray::V2(v) => v.len(),
        };
        Some((records, line_count))
    };
    let (start_records, _) = pose_at(0)?;
    let (end_records, _) = pose_at(65535)?;
    let (pose_records, line_count) = pose_at(effective_ratio)?;
    let start = contour(&start_records, line_count)?;
    let end = contour(&end_records, line_count)?;
    let mut pose = contour(&pose_records, line_count)?;
    if start.len() != end.len() || start.len() != pose.len() {
        return None;
    }
    for i in 0..start.len() {
        if start[i].line != end[i].line || start[i].line != pose[i].line {
            return None;
        }
    }
    let (fills, strokes) = pose_elements
        .iter()
        .find_map(|element| element.shape.as_deref())
        .map_or((Vec::new(), Vec::new()), |interior| {
            (interior.fills.clone(), interior.strokes.clone())
        });
    let fill = !fills.is_empty();
    let stroke = !strokes.is_empty();
    if !fill && !stroke {
        return None;
    }
    #[allow(
        clippy::format_push_string,
        reason = "styles equality key built by formatting (mirrors Java XML string compare)"
    )]
    let styles_key = format!("{fills:?}|{strokes:?}");
    // Start at a distinct corner in both source
    // endpoints; keep that cyclic order for
    // every ratio (Java lines 147-151).
    let rotation = hint_start(&start, &end);
    if rotation > 0 {
        pose.rotate_left(rotation);
    }
    Some(MorphSample {
        character_id,
        ratio: effective_ratio,
        tx: matrix.translate_x,
        ty: matrix.translate_y,
        curves: pose,
        styles_key,
        fill,
        stroke,
        fills,
        strokes,
    })
}

fn hint_start(start: &[Curve], end: &[Curve]) -> usize {
    let mut best = 0_usize;
    let mut strength = -1.0_f64;
    for i in 0..start.len() {
        let candidate = corner_strength(start, i).min(corner_strength(end, i));
        if candidate > strength {
            best = i;
            strength = candidate;
        }
    }
    best
}

fn corner_strength(curves: &[Curve], index: usize) -> f64 {
    let count = curves.len();
    let previous = &curves[(index + count - 1) % count];
    let current = &curves[index];
    let (ax, ay) = if previous.line {
        (current.x - previous.x, current.y - previous.y)
    } else {
        (current.x - previous.cx, current.y - previous.cy)
    };
    let (bx, by) = if current.line {
        (current.ex - current.x, current.ey - current.y)
    } else {
        (current.cx - current.x, current.cy - current.y)
    };
    let ax = f64::from(ax);
    let ay = f64::from(ay);
    let bx = f64::from(bx);
    let by = f64::from(by);
    let chord = (ax + bx).hypot(ay + by);
    if chord == 0.0 {
        0.0
    } else {
        (ax * by - ay * bx).abs() / chord
    }
}

/// DOMShape element for a sample pose (Java
/// `Sample.elements`, lines 73-101).
#[must_use]
pub fn sample_element(sample: &MorphSample) -> TimelineElement {
    use flex_xfl::{EdgeSegment, ElementKind, RawAttrs, ShapeEdge, ShapeInterior};
    let mut segments = Vec::with_capacity(sample.curves.len() + 1);
    if let Some(first) = sample.curves.first() {
        segments.push(EdgeSegment::MoveTo(
            f64::from(first.x + sample.tx),
            f64::from(first.y + sample.ty),
        ));
        for curve in &sample.curves {
            if curve.line {
                segments.push(EdgeSegment::LineTo(
                    f64::from(curve.ex + sample.tx),
                    f64::from(curve.ey + sample.ty),
                ));
            } else {
                segments.push(EdgeSegment::CurveTo(
                    f64::from(curve.cx + sample.tx),
                    f64::from(curve.cy + sample.ty),
                    f64::from(curve.ex + sample.tx),
                    f64::from(curve.ey + sample.ty),
                ));
            }
        }
    }
    TimelineElement {
        kind: ElementKind::Shape,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: None,
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: Some(Box::new(ShapeInterior {
            matrix: None,
            fills: sample.fills.clone(),
            strokes: sample.strokes.clone(),
            edges: vec![ShapeEdge {
                fill_style_0: 0,
                // SWF fill side 0 is XFL side 1 for this contour.
                fill_style_1: u16::from(sample.fill),
                stroke_style: u16::from(sample.stroke),
                segments,
                edges_raw: None,
                cubics_raw: None,
                decodable: true,
                alternate: false,
                raw_attrs: RawAttrs::new(),
            }],
        })),
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs: RawAttrs::new(),
    }
}
