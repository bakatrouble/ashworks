// SPDX-License-Identifier: LGPL-3.0-or-later
//! Morph record interpolation (Java
//! `SHAPERECORD` morph record walk subset).

use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::morph::{lerp_i32, straight_to_curve};
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn morph_records(
    start_records: &[ShapeRecord],
    end_records: &[ShapeRecord],
    ratio: i32,
) -> Vec<ShapeRecord> {
    use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    let mut out = Vec::new();
    let (mut start_pos, mut end_pos, mut pos) = ((0_i32, 0_i32), (0_i32, 0_i32), (0_i32, 0_i32));
    let mut s = 0usize;
    let mut e = 0usize;
    while s < start_records.len() && e < end_records.len() {
        let r1 = &start_records[s];
        let r2 = &end_records[e];
        s += 1;
        e += 1;
        if matches!(r1, ShapeRecord::StyleChange(_)) || matches!(r2, ShapeRecord::StyleChange(_)) {
            let scr1 = if let ShapeRecord::StyleChange(scr) = r1 {
                if scr.state_move_to {
                    start_pos = (scr.move_delta_x, scr.move_delta_y);
                }
                Some(scr.clone())
            } else {
                s -= 1;
                None
            };
            let scr2 = if let ShapeRecord::StyleChange(scr) = r2 {
                if scr.state_move_to {
                    end_pos = (scr.move_delta_x, scr.move_delta_y);
                }
                Some(scr.clone())
            } else {
                e -= 1;
                None
            };
            let any_move = scr1.as_ref().is_some_and(|x| x.state_move_to)
                || scr2.as_ref().is_some_and(|x| x.state_move_to);
            let mut scr = scr1.unwrap_or_default();
            if any_move {
                scr.move_delta_x = lerp_i32(start_pos.0, end_pos.0, ratio);
                scr.move_delta_y = lerp_i32(start_pos.1, end_pos.1, ratio);
                scr.state_move_to = scr.move_delta_x != pos.0 || scr.move_delta_y != pos.1;
                if scr.state_move_to {
                    pos = (scr.move_delta_x, scr.move_delta_y);
                }
            }
            out.push(ShapeRecord::StyleChange(scr));
            continue;
        }
        if matches!(r1, ShapeRecord::End(_)) {
            out.push(r1.clone());
            break;
        }
        if matches!(r2, ShapeRecord::End(_)) {
            out.push(r2.clone());
            break;
        }
        let curved1 = match r1 {
            ShapeRecord::Curved(c) => Some(c.clone()),
            ShapeRecord::Straight(sr) => Some(straight_to_curve(sr)),
            _ => None,
        };
        let curved2 = match r2 {
            ShapeRecord::Curved(c) => Some(c.clone()),
            ShapeRecord::Straight(sr) => Some(straight_to_curve(sr)),
            _ => None,
        };
        if let (Some(c1), Some(c2)) = (curved1, curved2) {
            if matches!(r1, ShapeRecord::Curved(_)) || matches!(r2, ShapeRecord::Curved(_)) {
                let mut cer = CurvedEdgeRecord {
                    num_bits: 0,
                    control_delta_x: lerp_i32(c1.control_delta_x, c2.control_delta_x, ratio),
                    control_delta_y: lerp_i32(c1.control_delta_y, c2.control_delta_y, ratio),
                    anchor_delta_x: lerp_i32(c1.anchor_delta_x, c2.anchor_delta_x, ratio),
                    anchor_delta_y: lerp_i32(c1.anchor_delta_y, c2.anchor_delta_y, ratio),
                };
                cer.calculate_bits();
                start_pos.0 += c1.control_delta_x + c1.anchor_delta_x;
                start_pos.1 += c1.control_delta_y + c1.anchor_delta_y;
                end_pos.0 += c2.control_delta_x + c2.anchor_delta_x;
                end_pos.1 += c2.control_delta_y + c2.anchor_delta_y;
                pos.0 += cer.control_delta_x + cer.anchor_delta_x;
                pos.1 += cer.control_delta_y + cer.anchor_delta_y;
                out.push(ShapeRecord::Curved(cer));
            } else {
                let ser = StraightEdgeRecord {
                    num_bits: 0,
                    general_line_flag: true,
                    vert_line_flag: false,
                    delta_x: lerp_delta(r1, r2, ratio, false),
                    delta_y: lerp_delta(r1, r2, ratio, true),
                };
                let mut ser = ser;
                start_pos.0 += delta_of(r1, false);
                start_pos.1 += delta_of(r1, true);
                end_pos.0 += delta_of(r2, false);
                end_pos.1 += delta_of(r2, true);
                pos.0 += ser.delta_x;
                // Upstream bug replicated: posY
                // accumulates deltaX in the straight
                // branch (MorphShapeTag.java:394).
                pos.1 += ser.delta_x;
                ser.simplify();
                ser.calculate_bits();
                out.push(ShapeRecord::Straight(ser));
            }
        }
    }
    out
}

fn lerp_delta(a: &ShapeRecord, b: &ShapeRecord, ratio: i32, y: bool) -> i32 {
    lerp_i32(delta_of(a, y), delta_of(b, y), ratio)
}

fn delta_of(record: &ShapeRecord, y: bool) -> i32 {
    match record {
        ShapeRecord::Straight(sr) => {
            if y {
                if sr.general_line_flag || sr.vert_line_flag {
                    sr.delta_y
                } else {
                    0
                }
            } else if sr.vert_line_flag && !sr.general_line_flag {
                0
            } else {
                sr.delta_x
            }
        }
        ShapeRecord::Curved(cr) => {
            if y {
                cr.control_delta_y + cr.anchor_delta_y
            } else {
                cr.control_delta_x + cr.anchor_delta_x
            }
        }
        _ => 0,
    }
}
