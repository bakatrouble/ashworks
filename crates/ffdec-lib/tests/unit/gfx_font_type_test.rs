// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-43 tests: GFxInputStream readers,
//! EdgeType unpacking, FontType parsing, and
//! DefineCompactedFont integration.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
use ffdec_lib::flash::tags::resolve_tag::ResolvedTag;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::gfx::edge_type::EdgeType;
use ffdec_lib::flash::types::gfx::font_type::FontType;
use ffdec_lib::flash::types::gfx::gfx_input_stream::GFxInputStream;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;

fn push_si15(out: &mut Vec<u8>, value: i32) {
    if (-64..64).contains(&value) {
        out.push(u8::try_from((value << 1) & 0xff).unwrap_or(0));
    } else {
        out.push(u8::try_from(((value & 0x7f) << 1) | 1).unwrap_or(0));
        out.push(u8::try_from((value >> 7) & 0xff).unwrap_or(0));
    }
}

fn push_ui15(out: &mut Vec<u8>, value: u32) {
    if value < 64 {
        out.push(u8::try_from(value << 1).unwrap_or(0xff));
    } else {
        out.push(u8::try_from(((value & 0x7f) << 1) | 1).unwrap_or(0));
        out.push(u8::try_from(value >> 7).unwrap_or(0xff));
    }
}

fn push_ui30(out: &mut Vec<u8>, value: u32) {
    if value < 64 {
        out.push(u8::try_from(value << 2).unwrap_or(0xff));
    } else if value < 16_384 {
        let packed = u16::try_from((value << 2) | 1).unwrap_or(u16::MAX);
        out.extend_from_slice(&packed.to_le_bytes());
    } else if value < (1 << 21) {
        let packed = (value << 2) | 2;
        out.push(u8::try_from(packed & 0xff).unwrap_or(0));
        out.push(u8::try_from((packed >> 8) & 0xff).unwrap_or(0));
        out.push(u8::try_from((packed >> 16) & 0xff).unwrap_or(0));
    } else {
        out.extend_from_slice(&((value << 2) | 3).to_le_bytes());
    }
}

/// Font byte image: header (23 bytes), one glyph
/// (offset 23), one glyph-info record, empty
/// kerning table.
fn font_bytes() -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"Test\0");
    out.extend_from_slice(&3u16.to_le_bytes()); // flags italic|bold
    out.extend_from_slice(&16u16.to_le_bytes()); // nominalSize
    out.extend_from_slice(&12u16.to_le_bytes()); // ascent
    out.extend_from_slice(&(-4i16).to_le_bytes()); // descent
    out.extend_from_slice(&2u16.to_le_bytes()); // leading
    out.extend_from_slice(&1u32.to_le_bytes()); // numGlyphs
    out.extend_from_slice(&10u32.to_le_bytes()); // glyphBytesLen
    // glyph section at font offset 23
    for value in [0, 0, 10, 20] {
        push_si15(&mut out, value);
    }
    push_ui15(&mut out, 1); // numContours
    push_si15(&mut out, 5); // moveToX
    push_si15(&mut out, -3); // moveToY
    push_ui30(&mut out, 2); // numEdgesRef: 1 edge, not reference
    out.extend_from_slice(&[0x50, 0x00]); // Edge_H12 value +5
    // glyphInfo
    out.extend_from_slice(&65u16.to_le_bytes()); // glyphCode 'A'
    out.extend_from_slice(&9i16.to_le_bytes()); // advanceX
    out.extend_from_slice(&23u32.to_le_bytes()); // globalOffset
    // kerning count 0
    push_ui30(&mut out, 0);
    out
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper parses a known-good fixture"
)]
fn parse_fixture_font() -> FontType {
    let bytes = font_bytes();
    assert_eq!(bytes.len(), 42);
    let mut gis = GFxInputStream::from_array(Arc::from(bytes));
    FontType::from_data(&mut gis).unwrap()
}

#[test]
fn font_type_header_and_info() {
    let font = parse_fixture_font();
    assert_eq!(font.font_name, "Test");
    assert_eq!(font.flags, 3);
    assert_eq!(font.nominal_size, 16);
    assert_eq!(font.ascent, 12);
    assert_eq!(font.descent, -4);
    assert_eq!(font.leading, 2);
    assert_eq!(font.glyph_info.len(), 1);
    assert_eq!(font.glyph_info[0].glyph_code, 65);
    assert_eq!(font.glyph_info[0].advance_x, 9);
    assert_eq!(font.glyph_info[0].global_offset, 23);
    assert!(font.kerning.is_empty());
}

#[test]
fn font_type_glyph_and_shape() {
    let font = parse_fixture_font();
    assert_eq!(font.glyphs.len(), 1);
    let glyph = &font.glyphs[0];
    assert_eq!(glyph.bounding_box, [0, 0, 10, 20]);
    assert_eq!(glyph.contours.len(), 1);
    let contour = &glyph.contours[0];
    assert_eq!(contour.move_to_x, 5);
    assert_eq!(contour.move_to_y, -3);
    assert!(!contour.is_reference);
    assert_eq!(contour.edges.len(), 1);
    assert_eq!(contour.edges[0].data, vec![0, 5, 0, 0, 0]);
    assert_eq!(contour.edges[0].to_string(), "[Edge data:0, 5, 0, 0, 0]");
}

#[test]
fn font_type_to_shape_records() {
    let font = parse_fixture_font();
    let shapes = font.get_glyph_shapes();
    assert_eq!(shapes.len(), 1);
    let records = &shapes[0].shape_records;
    // style, move, edge, close, end
    assert_eq!(records.len(), 5);
    assert!(matches!(records[1], ShapeRecord::StyleChange(_)));
    match &records[3] {
        ShapeRecord::Straight(straight) => assert_eq!(straight.delta_x, -5),
        other => panic!("expected closing straight edge, got {other:?}"),
    }
    assert!(matches!(records[4], ShapeRecord::End(_)));
}

#[test]
fn edge_h12_and_variable_readers() {
    let mut gis = GFxInputStream::from_array(Arc::from(vec![0x50_u8, 0x00]));
    let edge = EdgeType::from_data(&mut gis).unwrap();
    assert_eq!(edge.data, vec![0, 5, 0, 0, 0]);

    // SI15/UI15/UI30 round trips through the helpers.
    let mut bytes: Vec<u8> = Vec::new();
    push_si15(&mut bytes, -65);
    push_si15(&mut bytes, 100);
    push_ui15(&mut bytes, 100);
    push_ui30(&mut bytes, 300);
    push_ui30(&mut bytes, 100_000);
    let mut gis = GFxInputStream::from_array(Arc::from(bytes));
    assert_eq!(gis.read_si15().unwrap(), -65);
    assert_eq!(gis.read_si15().unwrap(), 100);
    assert_eq!(gis.read_ui15().unwrap(), 100);
    assert_eq!(gis.read_ui30().unwrap(), 300);
    assert_eq!(gis.read_ui30().unwrap(), 100_000);
}

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[test]
fn define_compacted_font_parses_font_type() {
    let mut payload: Vec<u8> = vec![0x08, 0x00]; // fontId 8
    payload.extend_from_slice(&font_bytes());
    let mut bytes = tag_header_word(1005, i32::try_from(payload.len()).unwrap()).to_vec();
    bytes.extend_from_slice(&payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    let stub = read_tag_stub(&data, &mut stream).unwrap();
    match resolve_gfx_tag(&stub, true) {
        ResolvedTag::DefineCompactedFont(tag) => {
            assert_eq!(tag.font_id, 8);
            assert_eq!(tag.fonts.len(), 1);
            assert_eq!(tag.fonts[0].font_name, "Test");
            assert_eq!(tag.fonts[0].glyphs[0].contours[0].move_to_x, 5);
        }
        other => panic!("expected DefineCompactedFont, got {other:?}"),
    }
}

#[test]
fn glyph_from_records_bounds_and_contours() {
    use ffdec_lib::flash::types::gfx::glyph_type::GlyphType;
    use ffdec_lib::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
    use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

    let records = vec![
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_move_to: true,
            move_delta_x: 10,
            move_delta_y: 20,
            ..StyleChangeRecord::default()
        }),
        ShapeRecord::Straight(StraightEdgeRecord {
            num_bits: 0,
            general_line_flag: true,
            vert_line_flag: false,
            delta_x: 30,
            delta_y: 0,
        }),
        ShapeRecord::Curved(CurvedEdgeRecord {
            num_bits: 0,
            control_delta_x: 10,
            control_delta_y: 10,
            anchor_delta_x: 10,
            anchor_delta_y: 0,
        }),
    ];
    let glyph = GlyphType::from_records(records);
    assert_eq!(glyph.bounding_box, [10, 20, 60, 30]);
    assert_eq!(glyph.contours.len(), 1);
    assert_eq!(glyph.contours[0].move_to_x, 10);
    assert_eq!(glyph.contours[0].move_to_y, 20);
    assert_eq!(glyph.contours[0].edges.len(), 2);
}
