//! Stored `<MorphShape>` on a shape-tween frame: Animate
//! writes the tween it computed (paired start/end curves per
//! outline) on the starting keyframe. Parsed and preserved
//! on `Frame.stored_morph`; publish does not consume it —
//! morphs are computed from the keyframes (FFDec's XFL
//! export never writes it and anicraft's reader ignores it;
//! Phoenix rebuilds its own from the keyframes). Points use
//! the morph-hint number form (units of 256 twips).

use crate::model::RawAttrs;
use crate::timeline::{attr, child, children_named, hint_point, raw_attrs};
use roxmltree::Node;

/// One `<MorphCurves>` record: a paired curve (A = start
/// shape, B = end shape); lines carry control == anchor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredMorphCurve {
    pub control_point_a: Option<(f64, f64)>,
    pub anchor_point_a: Option<(f64, f64)>,
    pub control_point_b: Option<(f64, f64)>,
    pub anchor_point_b: Option<(f64, f64)>,
    /// Authored `isLine` attribute, preserved raw.
    pub is_line: Option<String>,
    pub raw_attrs: RawAttrs,
}

/// One `<MorphSegment>`: the curves of one matched outline
/// pair plus their style refs (-1 for none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredMorphSegment {
    pub start_point_a: Option<(f64, f64)>,
    pub start_point_b: Option<(f64, f64)>,
    pub fill_index_1: Option<i32>,
    pub fill_index_2: Option<i32>,
    pub stroke_index_1: Option<i32>,
    pub stroke_index_2: Option<i32>,
    pub curves: Vec<StoredMorphCurve>,
    pub raw_attrs: RawAttrs,
}

/// The frame's stored computed shape tween, when present.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredMorph {
    /// `acceleration` attribute (ease), when authored.
    pub acceleration: Option<i32>,
    /// `mappingType` (`distributive`, `angular vertex`, …).
    pub mapping_type: Option<String>,
    pub segments: Vec<StoredMorphSegment>,
    pub raw_attrs: RawAttrs,
}

fn parse_i32(raw: Option<&str>) -> Option<i32> {
    raw.and_then(|v| v.trim().parse().ok())
}

/// Parse `<MorphShape>` under a frame node; malformed points
/// stay `None` (preserved, never fatal — publish ignores the
/// stored tween either way).
pub(crate) fn parse_stored_morph(node: Node) -> Option<StoredMorph> {
    let morph = child(node, "MorphShape")?;
    let segments = match child(morph, "morphSegments") {
        Some(list) => children_named(list, "MorphSegment")
            .iter()
            .map(|seg| {
                let curves = children_named(*seg, "MorphCurves")
                    .iter()
                    .map(|curve| StoredMorphCurve {
                        control_point_a: hint_point(attr(*curve, "controlPointA")),
                        anchor_point_a: hint_point(attr(*curve, "anchorPointA")),
                        control_point_b: hint_point(attr(*curve, "controlPointB")),
                        anchor_point_b: hint_point(attr(*curve, "anchorPointB")),
                        is_line: attr(*curve, "isLine").map(str::to_string),
                        raw_attrs: raw_attrs(*curve),
                    })
                    .collect();
                StoredMorphSegment {
                    start_point_a: hint_point(attr(*seg, "startPointA")),
                    start_point_b: hint_point(attr(*seg, "startPointB")),
                    fill_index_1: parse_i32(attr(*seg, "fillIndex1")),
                    fill_index_2: parse_i32(attr(*seg, "fillIndex2")),
                    stroke_index_1: parse_i32(attr(*seg, "strokeIndex1")),
                    stroke_index_2: parse_i32(attr(*seg, "strokeIndex2")),
                    curves,
                    raw_attrs: raw_attrs(*seg),
                }
            })
            .collect(),
        None => Vec::new(),
    };
    Some(StoredMorph {
        acceleration: parse_i32(attr(morph, "acceleration")),
        mapping_type: attr(morph, "mappingType").map(str::to_string),
        segments,
        raw_attrs: raw_attrs(morph),
    })
}
