// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-31 tests: DefineMorphShape + DefineMorphShape2.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::morph_fill_style::MorphFillStyle;
use ffdec_lib::flash::types::morph_fill_style_array::MorphFillStyleArray;
use ffdec_lib::flash::types::morph_line_style::MorphLineStyle;
use ffdec_lib::flash::types::morph_line_style_array::MorphLineStyleArray;
use ffdec_lib::flash::types::morph_line_style2::MorphLineStyle2;
use ffdec_lib::flash::types::rgba::Rgba;
use ffdec_lib::flash::types::shape::Shape;
use ffdec_lib::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[expect(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    if payload.len() < 63 {
        bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    } else {
        bytes.extend_from_slice(&tag_header_word(id, 0x3f));
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

const RECT_BYTES: [u8; 4] = [0x28, 0x45, 0xf1, 0x80];

#[test]
fn define_morph_shape_seek_edges() {
    // characterId 15, bounds x2, offset 25,
    // one solid morph fill, one V1 morph line,
    // start edges (end only), end edges (end only)
    // reached via seek.
    let mut payload: Vec<u8> = vec![0x0f, 0x00];
    payload.extend_from_slice(&RECT_BYTES);
    payload.extend_from_slice(&RECT_BYTES);
    payload.extend_from_slice(&25u32.to_le_bytes());
    // morph fills: count 1, solid, start/end RGBA
    payload.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    // morph lines V1: count 1, widths 20/30, colors
    payload.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 1, 2, 3, 4, 5, 6, 7, 8]);
    // start edges: numBits 1/1 + end record
    payload.extend_from_slice(&[0x11, 0x00]);
    // end edges at seek target
    payload.extend_from_slice(&[0x11, 0x00]);
    match resolve_tag(&stub_for(46, &payload)) {
        ResolvedTag::DefineMorphShape(tag) => assert_morph1_fields(&tag),
        other => panic!("expected DefineMorphShape, got {other:?}"),
    }
}

fn assert_morph1_fields(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_morph1_core(tag);
    assert_morph1_edges(tag);
}

fn assert_morph1_core(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_eq!(tag.character_id, 15);
    assert_eq!(tag.start_bounds.nbits, 5);
    assert_eq!(tag.end_bounds.x_min, 1);
    assert_eq!(tag.morph_fill_styles.fill_styles.len(), 1);
    let fill = &tag.morph_fill_styles.fill_styles[0];
    assert_eq!(fill.fill_style_type, MorphFillStyle::SOLID);
    assert_eq!(fill.start_color, Some(Rgba::new(10, 20, 30, 40)));
    assert_eq!(fill.end_color, Some(Rgba::new(50, 60, 70, 80)));
    match &tag.morph_line_styles {
        MorphLineStyleArray::V1(styles) => {
            assert_eq!(styles.len(), 1);
            assert_eq!(styles[0].start_width, 20);
            assert_eq!(styles[0].end_width, 30);
            assert_eq!(styles[0].end_color, Rgba::new(5, 6, 7, 8));
        }
        MorphLineStyleArray::V2(_) => panic!("expected V1 morph lines"),
    }
}

fn assert_morph1_edges(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_eq!(tag.start_edges.shape_records.len(), 1);
    assert!(tag.start_edges.shape_records[0].is_end());
    assert_eq!(tag.end_edges.num_fill_bits, 1);
    assert_eq!(tag.end_edges.shape_records.len(), 1);
}

#[test]
fn define_morph_shape2_header_and_v2_lines() {
    // characterId 16, bounds x4, reserved/flags
    // byte 0x03, offset 30, fills, V2 morph line
    // with miter + morph fill, edges.
    let mut payload: Vec<u8> = vec![0x10, 0x00];
    for _ in 0..4 {
        payload.extend_from_slice(&RECT_BYTES);
    }
    payload.push(0x03);
    payload.extend_from_slice(&30u32.to_le_bytes());
    payload.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    // V2 line: count, widths, AA 06 flags, miter, fill
    payload.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 0xaa, 0x06]);
    payload.extend_from_slice(&0x0280u16.to_le_bytes());
    payload.extend_from_slice(&[0x00, 1, 1, 1, 1, 2, 2, 2, 2]);
    payload.extend_from_slice(&[0x11, 0x00]);
    payload.extend_from_slice(&[0x11, 0x00]);
    match resolve_tag(&stub_for(84, &payload)) {
        ResolvedTag::DefineMorphShape2(tag) => assert_morph2_fields(&tag),
        other => panic!("expected DefineMorphShape2, got {other:?}"),
    }
}

fn assert_morph2_fields(
    tag: &ffdec_lib::flash::tags::define_morph_shape2_tag::DefineMorphShape2Tag,
) {
    assert_eq!(tag.character_id, 16);
    assert_eq!(tag.start_edge_bounds.nbits, 5);
    assert_eq!(tag.end_edge_bounds.x_min, 1);
    assert_eq!(tag.reserved, 0);
    assert!(tag.uses_non_scaling_strokes);
    assert!(tag.uses_scaling_strokes);
    match &tag.morph_line_styles {
        MorphLineStyleArray::V2(styles) => {
            assert_eq!(styles.len(), 1);
            assert_eq!(styles[0].start_width, 20);
            assert_eq!(styles[0].end_width, 30);
            assert_eq!(styles[0].miter_limit_factor, 2.5);
            assert!(styles[0].fill_type.is_some());
        }
        MorphLineStyleArray::V1(_) => panic!("expected V2 morph lines"),
    }
    assert_eq!(tag.end_edges.shape_records.len(), 1);
}

fn style_move(x: i32, y: i32) -> ShapeRecord {
    ShapeRecord::StyleChange(StyleChangeRecord {
        state_move_to: true,
        move_delta_x: x,
        move_delta_y: y,
        ..StyleChangeRecord::default()
    })
}

fn straight_rec(dx: i32, dy: i32) -> ShapeRecord {
    ShapeRecord::Straight(StraightEdgeRecord {
        general_line_flag: true,
        delta_x: dx,
        delta_y: dy,
        ..StraightEdgeRecord::default()
    })
}

fn curved_rec(cx: i32, cy: i32, ax: i32, ay: i32) -> ShapeRecord {
    ShapeRecord::Curved(CurvedEdgeRecord {
        control_delta_x: cx,
        control_delta_y: cy,
        anchor_delta_x: ax,
        anchor_delta_y: ay,
        ..CurvedEdgeRecord::default()
    })
}

fn end_rec() -> ShapeRecord {
    ShapeRecord::End(EndShapeRecord::default())
}

fn edges(records: Vec<ShapeRecord>) -> Shape {
    Shape {
        shape_records: records,
        ..Shape::default()
    }
}

/// Morph tag with one solid fill, one V1 line, and
/// move + straight + curved + end on both sides.
fn ratio_tag() -> ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag {
    use ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag;
    let mut tag = DefineMorphShapeTag::new();
    tag.morph_fill_styles = MorphFillStyleArray {
        fill_styles: vec![MorphFillStyle {
            fill_style_type: MorphFillStyle::SOLID,
            start_color: Some(Rgba::new(0, 0, 0, 255)),
            end_color: Some(Rgba::new(255, 255, 255, 255)),
            ..MorphFillStyle::default()
        }],
    };
    tag.morph_line_styles = MorphLineStyleArray::V1(vec![MorphLineStyle {
        start_width: 100,
        end_width: 200,
        start_color: Rgba::new(10, 20, 30, 40),
        end_color: Rgba::new(110, 120, 130, 140),
    }]);
    tag.start_edges = edges(vec![
        style_move(100, 200),
        straight_rec(100, 0),
        curved_rec(10, 20, 30, 40),
        end_rec(),
    ]);
    tag.end_edges = edges(vec![
        style_move(300, 400),
        straight_rec(300, 100),
        curved_rec(110, 220, 330, 440),
        end_rec(),
    ]);
    tag
}

fn assert_move(record: &ShapeRecord, x: i32, y: i32) {
    match record {
        ShapeRecord::StyleChange(scr) => {
            assert!(scr.state_move_to, "move flag set");
            assert_eq!((scr.move_delta_x, scr.move_delta_y), (x, y));
        }
        other => panic!("expected style change move, got {other:?}"),
    }
}

fn assert_straight(record: &ShapeRecord, dx: i32, dy: i32) {
    match record {
        ShapeRecord::Straight(ser) => {
            assert_eq!((ser.delta_x, ser.delta_y), (dx, dy));
        }
        other => panic!("expected straight edge, got {other:?}"),
    }
}

fn assert_curved(record: &ShapeRecord, cx: i32, cy: i32, ax: i32, ay: i32) {
    match record {
        ShapeRecord::Curved(cer) => {
            assert_eq!(
                (
                    cer.control_delta_x,
                    cer.control_delta_y,
                    cer.anchor_delta_x,
                    cer.anchor_delta_y
                ),
                (cx, cy, ax, ay)
            );
        }
        other => panic!("expected curved edge, got {other:?}"),
    }
}

#[test]
fn morph_shape_at_ratio_endpoints() {
    let tag = ratio_tag();

    // Ratio 0: start side verbatim (straight
    // simplifies: dy==0 clears the general flag).
    let at0 = tag.get_shape_at_ratio(0);
    assert_eq!(at0.shape_records.len(), 4);
    assert_move(&at0.shape_records[0], 100, 200);
    assert_straight(&at0.shape_records[1], 100, 0);
    match &at0.shape_records[1] {
        ShapeRecord::Straight(ser) => assert!(!ser.general_line_flag && !ser.vert_line_flag),
        other => panic!("expected straight edge, got {other:?}"),
    }
    assert_curved(&at0.shape_records[2], 10, 20, 30, 40);
    assert!(at0.shape_records[3].is_end());
    assert_eq!(
        at0.fill_styles.fill_styles[0].color,
        Some(Rgba::new(0, 0, 0, 255))
    );
    match &at0.line_styles {
        LineStyleArray::V1(lines) => {
            assert_eq!(lines[0].width, 100);
            assert_eq!(lines[0].color, Some(Rgba::new(10, 20, 30, 40)));
        }
        other @ LineStyleArray::V2(_) => panic!("expected V1 line styles, got {other:?}"),
    }

    // Ratio MAX: end side verbatim.
    let at_max = tag.get_shape_at_ratio(65535);
    assert_move(&at_max.shape_records[0], 300, 400);
    assert_straight(&at_max.shape_records[1], 300, 100);
    assert_curved(&at_max.shape_records[2], 110, 220, 330, 440);
    assert_eq!(
        at_max.fill_styles.fill_styles[0].color,
        Some(Rgba::new(255, 255, 255, 255))
    );
    match &at_max.line_styles {
        LineStyleArray::V1(lines) => assert_eq!(lines[0].width, 200),
        other @ LineStyleArray::V2(_) => panic!("expected V1 line styles, got {other:?}"),
    }
}

#[test]
fn morph_shape_at_ratio_midpoint() {
    // Midpoint 32768: Math.round lerps (see the
    // Java formula at MorphShapeTag.java:327-389).
    let tag = ratio_tag();
    let mid = tag.get_shape_at_ratio(32768);
    assert_move(&mid.shape_records[0], 200, 300);
    assert_straight(&mid.shape_records[1], 200, 50);
    assert_curved(&mid.shape_records[2], 60, 120, 180, 240);
    assert_eq!(
        mid.fill_styles.fill_styles[0].color,
        Some(Rgba::new(128, 128, 128, 255))
    );
    match &mid.line_styles {
        LineStyleArray::V1(lines) => {
            assert_eq!(lines[0].width, 150);
            assert_eq!(lines[0].color, Some(Rgba::new(60, 70, 80, 90)));
        }
        other @ LineStyleArray::V2(_) => panic!("expected V1 line styles, got {other:?}"),
    }
}

#[test]
fn morph_shape_at_ratio_asymmetric_style_change() {
    // Only the end side carries a move: the start
    // index stays put (Java startIndex-- repaint).
    use ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag;
    let mut tag = DefineMorphShapeTag::new();
    tag.start_edges = edges(vec![straight_rec(10, 10), end_rec()]);
    tag.end_edges = edges(vec![style_move(50, 60), straight_rec(110, 110), end_rec()]);
    let shape = tag.get_shape_at_ratio(65535);
    assert_eq!(shape.shape_records.len(), 3);
    assert_move(&shape.shape_records[0], 50, 60);
    assert_straight(&shape.shape_records[1], 110, 110);
    assert!(shape.shape_records[2].is_end());
}

#[test]
fn morph_shape_at_ratio_straight_to_curve_conversion() {
    // Straight start converts through its midpoint
    // (SHAPERECORD.java:199-207) against a curved end.
    use ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag;
    let mut tag = DefineMorphShapeTag::new();
    tag.start_edges = edges(vec![straight_rec(100, 50), end_rec()]);
    tag.end_edges = edges(vec![curved_rec(200, 100, 300, 100), end_rec()]);
    let at0 = tag.get_shape_at_ratio(0);
    assert_curved(&at0.shape_records[0], 50, 25, 50, 25);
    let at_max = tag.get_shape_at_ratio(65535);
    assert_curved(&at_max.shape_records[0], 200, 100, 300, 100);
}

#[test]
fn morph_shape2_at_ratio_v2_lines() {
    use ffdec_lib::flash::tags::define_morph_shape2_tag::DefineMorphShape2Tag;
    let mut tag = DefineMorphShape2Tag::new();
    tag.morph_line_styles = MorphLineStyleArray::V2(vec![MorphLineStyle2 {
        start_width: 100,
        end_width: 200,
        start_cap_style: 2,
        join_style: 1,
        end_cap_style: 1,
        start_color: Some(Rgba::new(10, 20, 30, 40)),
        end_color: Some(Rgba::new(110, 120, 130, 140)),
        ..MorphLineStyle2::default()
    }]);
    tag.start_edges = edges(vec![end_rec()]);
    tag.end_edges = edges(vec![end_rec()]);
    let shape = tag.get_shape_at_ratio(65535);
    match &shape.line_styles {
        LineStyleArray::V2(lines) => {
            assert_eq!(lines[0].width, 200);
            assert_eq!(lines[0].start_cap_style, 2);
            assert_eq!(lines[0].join_style, 1);
            assert_eq!(lines[0].end_cap_style, 1);
            assert_eq!(lines[0].color, Some(Rgba::new(110, 120, 130, 140)));
            assert!(lines[0].fill_type.is_none());
        }
        other @ LineStyleArray::V1(_) => panic!("expected V2 line styles, got {other:?}"),
    }
}
