// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared core of
//! `com.jpexs.decompiler.flash.tags.base.MorphShapeTag`
//! (the morph tag structs inline the Java base
//! fields). Ported: `MAX_RATIO` and
//! `getShapeAtRatio` (:63, :284-406). Rendering
//! entry points stay with their exporters.

use crate::flash::math::point2d::java_round_i32;
use crate::flash::types::morph_fill_style_array::MorphFillStyleArray;
use crate::flash::types::morph_line_style_array::MorphLineStyleArray;
use crate::flash::types::shape::Shape;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

/// Maximum morph ratio (Java `MAX_RATIO`,
/// MorphShapeTag.java:63).
pub const MAX_RATIO: i32 = 65535;

/// Interpolated delta at a ratio (Java
/// `start + (int) Math.round((end - start) * ratio
/// / (double) MAX_RATIO)`).
#[allow(
    clippy::cast_precision_loss,
    reason = "Java computes the lerp in double the same way"
)]
fn lerp_delta(start: i32, end: i32, ratio: i32) -> i32 {
    start + java_round_i32(f64::from(end - start) * f64::from(ratio) / f64::from(MAX_RATIO))
}

/// Curved-edge view of a record (Java
/// `instanceof CurvedEdgeRecord` / straight
/// conversion, MorphShapeTag.java:345-356).
fn as_curved(record: &ShapeRecord) -> Option<CurvedEdgeRecord> {
    match record {
        ShapeRecord::Curved(cer) => Some(cer.clone()),
        ShapeRecord::Straight(ser) => Some(ShapeRecord::straight_to_curve(ser)),
        _ => None,
    }
}

/// Straight-edge view of a record (Java
/// `instanceof StraightEdgeRecord`,
/// MorphShapeTag.java:374-381).
fn as_straight(record: &ShapeRecord) -> Option<StraightEdgeRecord> {
    match record {
        ShapeRecord::Straight(ser) => Some(ser.clone()),
        _ => None,
    }
}

/// Paired-walk positions (Java `startPosX` /
/// `endPosX` / `posX` locals, MorphShapeTag.java:289-294).
#[derive(Default)]
struct WalkState {
    start_pos_x: i32,
    start_pos_y: i32,
    end_pos_x: i32,
    end_pos_y: i32,
    pos_x: i32,
    pos_y: i32,
}

/// Style-change step (Java MorphShapeTag.java:302-332):
/// a side without a style change rewinds its index.
fn style_change_step(
    state: &mut WalkState,
    edge1: &ShapeRecord,
    edge2: &ShapeRecord,
    start_index: &mut isize,
    end_index: &mut isize,
    ratio: i32,
) -> ShapeRecord {
    let scr1 = if let ShapeRecord::StyleChange(scr) = edge1 {
        if scr.state_move_to {
            state.start_pos_x = scr.move_delta_x;
            state.start_pos_y = scr.move_delta_y;
        }
        scr.clone()
    } else {
        *start_index -= 1;
        StyleChangeRecord::default()
    };
    let scr2 = if let ShapeRecord::StyleChange(scr) = edge2 {
        if scr.state_move_to {
            state.end_pos_x = scr.move_delta_x;
            state.end_pos_y = scr.move_delta_y;
        }
        scr.clone()
    } else {
        *end_index -= 1;
        StyleChangeRecord::default()
    };
    let mut scr = scr1.clone();
    if scr1.state_move_to || scr2.state_move_to {
        scr.move_delta_x = lerp_delta(state.start_pos_x, state.end_pos_x, ratio);
        scr.move_delta_y = lerp_delta(state.start_pos_y, state.end_pos_y, ratio);
        scr.state_move_to = scr.move_delta_x != state.pos_x || scr.move_delta_y != state.pos_y;
    }
    ShapeRecord::StyleChange(scr)
}

/// Curved step (Java MorphShapeTag.java:360-372).
fn curved_step(
    state: &mut WalkState,
    cer1: &CurvedEdgeRecord,
    cer2: &CurvedEdgeRecord,
    ratio: i32,
) -> ShapeRecord {
    let mut cer = CurvedEdgeRecord {
        control_delta_x: lerp_delta(cer1.control_delta_x, cer2.control_delta_x, ratio),
        control_delta_y: lerp_delta(cer1.control_delta_y, cer2.control_delta_y, ratio),
        anchor_delta_x: lerp_delta(cer1.anchor_delta_x, cer2.anchor_delta_x, ratio),
        anchor_delta_y: lerp_delta(cer1.anchor_delta_y, cer2.anchor_delta_y, ratio),
        num_bits: 0,
    };
    state.start_pos_x += cer1.control_delta_x + cer1.anchor_delta_x;
    state.start_pos_y += cer1.control_delta_y + cer1.anchor_delta_y;
    state.end_pos_x += cer2.control_delta_x + cer2.anchor_delta_x;
    state.end_pos_y += cer2.control_delta_y + cer2.anchor_delta_y;
    state.pos_x += cer.control_delta_x + cer.anchor_delta_x;
    state.pos_y += cer.control_delta_y + cer.anchor_delta_y;
    cer.calculate_bits();
    ShapeRecord::Curved(cer)
}

/// Straight step (Java MorphShapeTag.java:385-398).
/// Preserves the upstream `posY += ser.deltaX`
/// typo (:395).
fn straight_step(
    state: &mut WalkState,
    ser1: &StraightEdgeRecord,
    ser2: &StraightEdgeRecord,
    ratio: i32,
) -> ShapeRecord {
    let mut ser = StraightEdgeRecord {
        num_bits: 0,
        general_line_flag: true,
        vert_line_flag: false,
        delta_x: lerp_delta(ser1.delta_x, ser2.delta_x, ratio),
        delta_y: lerp_delta(ser1.delta_y, ser2.delta_y, ratio),
    };
    state.start_pos_x += ser1.delta_x;
    state.start_pos_y += ser1.delta_y;
    state.end_pos_x += ser2.delta_x;
    state.end_pos_y += ser2.delta_y;
    state.pos_x += ser.delta_x;
    state.pos_y += ser.delta_x;
    ser.simplify();
    ser.calculate_bits();
    ShapeRecord::Straight(ser)
}

/// Shape at a morph ratio (Java `getShapeAtRatio`,
/// MorphShapeTag.java:284-406). The paired start/end
/// record walks advance together; a style change on
/// one side only re-reads that side next iteration
/// (upstream index decrement).
#[must_use]
#[allow(
    clippy::cast_sign_loss,
    reason = "the loop condition guards both indices to >= 0 before indexing"
)]
pub fn get_shape_at_ratio(
    morph_fill_styles: &MorphFillStyleArray,
    morph_line_styles: &MorphLineStyleArray,
    shape_num: i32,
    start_edges: &Shape,
    end_edges: &Shape,
    ratio: i32,
) -> ShapeWithStyle {
    let fill_styles = morph_fill_styles.get_fill_styles_at(ratio);
    let line_styles = morph_line_styles.get_line_styles_at(shape_num, ratio);
    let mut final_records: Vec<ShapeRecord> = Vec::new();
    let mut state = WalkState::default();
    // Signed indices mirror the Java int loop
    // counters (the style-change decrement can
    // transiently reach -1 before the increment).
    let (mut start_index, mut end_index) = (0isize, 0isize);
    while start_index >= 0
        && end_index >= 0
        && (start_index as usize) < start_edges.shape_records.len()
        && (end_index as usize) < end_edges.shape_records.len()
    {
        let edge1 = &start_edges.shape_records[start_index as usize];
        let edge2 = &end_edges.shape_records[end_index as usize];
        if matches!(edge1, ShapeRecord::StyleChange(_))
            || matches!(edge2, ShapeRecord::StyleChange(_))
        {
            let record = style_change_step(
                &mut state,
                edge1,
                edge2,
                &mut start_index,
                &mut end_index,
                ratio,
            );
            final_records.push(record);
            start_index += 1;
            end_index += 1;
            continue;
        }
        if matches!(edge1, ShapeRecord::End(_)) {
            final_records.push(edge1.clone());
            break;
        }
        if matches!(edge2, ShapeRecord::End(_)) {
            final_records.push(edge2.clone());
            break;
        }
        if matches!(edge1, ShapeRecord::Curved(_)) || matches!(edge2, ShapeRecord::Curved(_)) {
            if let (Some(cer1), Some(cer2)) = (as_curved(edge1), as_curved(edge2)) {
                final_records.push(curved_step(&mut state, &cer1, &cer2, ratio));
            }
        } else if let (Some(ser1), Some(ser2)) = (as_straight(edge1), as_straight(edge2)) {
            final_records.push(straight_step(&mut state, &ser1, &ser2, ratio));
        }
        start_index += 1;
        end_index += 1;
    }
    ShapeWithStyle {
        fill_styles,
        line_styles,
        num_fill_bits: 0,
        num_line_bits: 0,
        shape_records: final_records,
    }
}
