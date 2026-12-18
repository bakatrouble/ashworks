// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! GFx writer tests — `GfxOutputStream`
//! primitives vs `GFxInputStream` readers,
//! `EdgeType.write` band round-trips, and
//! FontType/FontTextureInfo tag round-trips.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
use ffdec_lib::flash::tags::gfx::define_compacted_font::DefineCompactedFont;
use ffdec_lib::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
use ffdec_lib::flash::tags::resolve_tag::ResolvedTag;
use ffdec_lib::flash::tags::tag::Tag;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::gfx::contour_type::ContourType;
use ffdec_lib::flash::types::gfx::edge_type::EdgeType;
use ffdec_lib::flash::types::gfx::gfx_input_stream::GFxInputStream;
use ffdec_lib::flash::types::gfx::gfx_output_stream::GfxOutputStream;
use ffdec_lib::flash::types::gfx::glyph_info_type::GlyphInfoType;
use ffdec_lib::flash::types::gfx::glyph_type::GlyphType;
use ffdec_lib::flash::types::gfx::kerning_pair_type::KerningPairType;

fn gfx_stream(bytes: &[u8]) -> GFxInputStream {
    GFxInputStream::from_array(Arc::from(bytes))
}

#[test]
#[allow(
    clippy::cognitive_complexity,
    clippy::expect_used,
    reason = "straight-line primitive round-trip sequence"
)]
fn gfx_primitives_round_trip() {
    let mut sos = SwfOutputStream::new(3, "UTF-8");
    {
        let mut gos = GfxOutputStream::new(&mut sos);
        gos.write_ui8(0xab);
        gos.write_ui16(0x1234);
        gos.write_si16(-5);
        gos.write_ui32(0xdead_beef);
        gos.write_si8(-3);
        gos.write_si15(10);
        gos.write_si15(1000);
        gos.write_si15(-1000);
        gos.write_ui15(63);
        gos.write_ui15(1000);
        gos.write_ui30(63);
        gos.write_ui30(1000);
        gos.write_ui30(100_000);
        gos.write_ui30(1_000_000_000);
        gos.write_float(1.5).expect("float write");
        assert!(gos.get_pos() > 0);
    }
    let bytes = sos.finish();
    let mut gis = gfx_stream(&bytes);
    assert_eq!(gis.read_ui8().unwrap(), 0xab);
    assert_eq!(gis.read_ui16().unwrap(), 0x1234);
    assert_eq!(gis.read_si16().unwrap(), -5);
    assert_eq!(gis.read_ui32().unwrap(), 0xdead_beef);
    assert_eq!(gis.read_si8().unwrap(), -3);
    assert_eq!(gis.read_si15().unwrap(), 10);
    assert_eq!(gis.read_si15().unwrap(), 1000);
    assert_eq!(gis.read_si15().unwrap(), -1000);
    assert_eq!(gis.read_ui15().unwrap(), 63);
    assert_eq!(gis.read_ui15().unwrap(), 1000);
    assert_eq!(gis.read_ui30().unwrap(), 63);
    assert_eq!(gis.read_ui30().unwrap(), 1000);
    assert_eq!(gis.read_ui30().unwrap(), 100_000);
    assert_eq!(gis.read_ui30().unwrap(), 1_000_000_000);
    assert_eq!(gis.read_float().unwrap(), 1.5);
}

#[allow(
    clippy::expect_used,
    reason = "edge bytes written by the port writer parse by construction"
)]
fn edge_round_trip(edge: &EdgeType) -> EdgeType {
    let mut sos = SwfOutputStream::new(3, "UTF-8");
    {
        let mut gos = GfxOutputStream::new(&mut sos);
        edge.write(&mut gos);
    }
    let bytes = sos.finish();
    let mut gis = gfx_stream(&bytes);
    EdgeType::from_data(&mut gis).expect("edge parse")
}

fn assert_edge(edge: &EdgeType) {
    let back = edge_round_trip(edge);
    assert_eq!(back.data[0], edge.data[0], "kind for {edge:?}");
    for index in 1..edge.data.len() {
        assert_eq!(
            back.data[index], edge.data[index],
            "operand {index} for {edge:?} (back {back:?})"
        );
    }
}

#[test]
fn edge_write_bands_round_trip() {
    // H / V lines: 12-bit and 20-bit forms.
    assert_edge(&EdgeType::new_axis(false, 100));
    assert_edge(&EdgeType::new_axis(false, -100));
    assert_edge(&EdgeType::new_axis(false, 5000));
    assert_edge(&EdgeType::new_axis(true, -300));
    assert_edge(&EdgeType::new_axis(true, 9000));
    // Lines: L6 / L10 / L14 / L18 bands.
    assert_edge(&EdgeType::new_line(10, -5));
    assert_edge(&EdgeType::new_line(100, -200));
    assert_edge(&EdgeType::new_line(5000, -6000));
    assert_edge(&EdgeType::new_line(20_000, -30_000));
    // Quads across bands (writer picks by min/max).
    assert_edge(&EdgeType::new_quad(5, -3, 7, 2));
    assert_edge(&EdgeType::new_quad(100, -200, 300, -50));
    assert_edge(&EdgeType::new_quad(5000, -4000, 6000, -3000));
    assert_edge(&EdgeType::new_quad(40_000, -50_000, 60_000, -30_000));
    assert_edge(&EdgeType::new_quad(100_000, -100_000, 200_000, -200_000));
}

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "masked header bytes always fit u8; test helper builds in-memory bytes"
)]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    if payload.len() < 63 {
        let word = (id << 6) | i32::try_from(payload.len()).unwrap_or(63);
        bytes.push(u8::try_from(word & 0xff).unwrap());
        bytes.push(u8::try_from((word >> 8) & 0xff).unwrap());
    } else {
        let word = (id << 6) | 63;
        bytes.push(u8::try_from(word & 0xff).unwrap());
        bytes.push(u8::try_from((word >> 8) & 0xff).unwrap());
        bytes.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
    }
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).expect("stub header")
}

#[test]
#[allow(
    clippy::expect_used,
    reason = "serialization is infallible by construction"
)]
fn compacted_font_round_trip() {
    use ffdec_lib::flash::types::gfx::font_type::FontType;
    let font = FontType {
        font_name: "Test".to_string(),
        flags: 3,
        nominal_size: 16,
        ascent: 12,
        descent: -4,
        leading: 2,
        glyphs: vec![GlyphType {
            bounding_box: [0, 10, 20, 30],
            contours: vec![ContourType {
                move_to_x: 5,
                move_to_y: 5,
                edges: vec![EdgeType::new_line(10, 0), EdgeType::new_quad(3, 4, 6, 8)],
                is_reference: false,
                reference: 0,
            }],
        }],
        glyph_info: vec![GlyphInfoType {
            glyph_code: 65,
            advance_x: 100,
            global_offset: 0,
        }],
        kerning: vec![KerningPairType {
            char1: 65,
            char2: 66,
            advance: -5,
        }],
    };
    let tag = ResolvedTag::DefineCompactedFont(DefineCompactedFont {
        tag: Tag::new(1005, "DefineCompactedFont", None),
        font_id: 8,
        font_data: ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::empty(),
        fonts: vec![font],
    });
    let bytes1 = tag.get_data_bytes(3).expect("compacted font bytes");
    let stub = stub_for(1005, &bytes1);
    let parsed = resolve_gfx_tag(&stub, true);
    let ResolvedTag::DefineCompactedFont(parsed_tag) = &parsed else {
        panic!("expected DefineCompactedFont, got {parsed:?}");
    };
    assert_eq!(parsed_tag.font_id, 8);
    assert_eq!(parsed_tag.fonts.len(), 1);
    let font = &parsed_tag.fonts[0];
    assert_eq!(font.font_name, "Test");
    assert_eq!(font.flags, 3);
    assert_eq!(font.nominal_size, 16);
    assert_eq!(font.glyphs.len(), 1);
    assert_eq!(font.glyphs[0].bounding_box, [0, 10, 20, 30]);
    assert_eq!(font.glyphs[0].contours.len(), 1);
    assert_eq!(font.glyphs[0].contours[0].edges.len(), 2);
    assert_eq!(font.glyph_info[0].glyph_code, 65);
    assert_eq!(font.glyph_info[0].advance_x, 100);
    assert!(font.glyph_info[0].global_offset > 0);
    assert_eq!(font.kerning[0].advance, -5);
    let bytes2 = parsed.get_data_bytes(3).expect("second serialization");
    assert_eq!(bytes1, bytes2, "compacted font serialization not stable");
}

#[test]
#[allow(
    clippy::expect_used,
    reason = "serialization is infallible by construction"
)]
fn font_texture_info_round_trip() {
    fn netstring(value: &str) -> Vec<u8> {
        let mut out = vec![u8::try_from(value.len()).unwrap_or(0)];
        out.extend_from_slice(value.as_bytes());
        out
    }
    let mut payload: Vec<u8> = vec![0x03, 0x00, 0x01, 0x00, 0x02, 0x00];
    payload.extend_from_slice(&netstring("tex"));
    payload.extend_from_slice(&[0x80, 0x00, 0x40, 0x00, 0x02, 0x10, 0x00]);
    payload.extend_from_slice(&1u16.to_le_bytes());
    for f in [0.0f32, 0.5, 1.0, 0.25, 2.0, 3.0] {
        payload.extend_from_slice(&f.to_le_bytes());
    }
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&9u16.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&4u16.to_le_bytes());
    payload.extend_from_slice(&7u16.to_le_bytes());
    let tag = resolve_gfx_tag(&stub_for(1002, &payload), true);
    let ResolvedTag::FontTextureInfo(parsed) = &tag else {
        panic!("expected FontTextureInfo, got {tag:?}");
    };
    assert_eq!(parsed.tex_glyphs.len(), 1);
    assert_eq!(parsed.fonts[0].glyph_indices[0].index_in_texture, 7);
    let bytes1 = tag.get_data_bytes(3).expect("texture info bytes");
    assert_eq!(bytes1, payload, "texture info field serialization differs");
    let tag2 = resolve_gfx_tag(&stub_for(1002, &bytes1), true);
    let bytes2 = tag2.get_data_bytes(3).expect("second serialization");
    assert_eq!(bytes1, bytes2);
}
