// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! button/place/shape/text-font/sprite/gfx families,
//! split from `swf_tag_serialize_test` for the
//! layout gate.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag_with_version};
use ffdec_lib::flash::tags::tag_stub::{TagStub, read_tag_stub};

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
#[expect(clippy::expect_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> TagStub {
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

fn resolve(id: i32, payload: &[u8], version: i32) -> ResolvedTag {
    let stub = stub_for(id, payload);
    let tag = resolve_tag_with_version(&stub, Some(version));
    assert!(
        !matches!(tag, ResolvedTag::Error(_)),
        "tag id {id} failed to resolve from {payload:02x?}"
    );
    tag
}

/// Parse -> serialize -> parse -> serialize must
/// be stable; returns (first tag, first bytes).
#[expect(
    clippy::expect_used,
    reason = "round-trip serialization is infallible by construction"
)]
fn assert_round_trip(id: i32, payload: &[u8], version: i32) -> (ResolvedTag, Vec<u8>) {
    let tag = resolve(id, payload, version);
    let bytes1 = tag.get_data_bytes(version).expect("first serialization");
    let tag2 = resolve(id, &bytes1, version);
    let bytes2 = tag2.get_data_bytes(version).expect("second serialization");
    assert_eq!(
        bytes1, bytes2,
        "tag id {id} serialization not stable:\nfirst  {bytes1:02x?}\nsecond {bytes2:02x?}"
    );
    (tag, bytes1)
}

fn assert_exact(id: i32, payload: &[u8], version: i32) -> ResolvedTag {
    let (tag, bytes) = assert_round_trip(id, payload, version);
    assert_eq!(
        bytes, payload,
        "tag id {id} first serialization differs from crafted payload"
    );
    tag
}

#[test]
fn button_family_round_trip() {
    // DefineButton (7): record with blend+filter, end marker, action bytes.
    let mut payload: Vec<u8> = vec![0x0b, 0x00, 0x3b, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80];
    payload.push(0x01);
    payload.push(0x01);
    payload.extend_from_slice(&[0; 8]);
    payload.push(0x08);
    payload.push(0x09);
    payload.extend_from_slice(&[0x00, 0x96, 0x05]);
    let tag = assert_round_trip(7, &payload, 10).0;
    match tag {
        ResolvedTag::DefineButton(t) => assert_eq!(t.button_id, 11),
        other => panic!("expected DefineButton, got {other:?}"),
    }
    // DefineButton2 (34): record + cond actions.
    let payload2 = [
        0x0b, 0x00, 0x01, 0x09, 0x00, 0x01, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80, 0xcf, 0xa0,
        0x4e, 0x60, 0x00, 0x06, 0x00, 0x81, 0x83, 0x96, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let tag = assert_round_trip(34, &payload2, 10).0;
    match tag {
        ResolvedTag::DefineButton2(t) => {
            assert_eq!(t.characters.len(), 1);
            assert_eq!(t.actions.len(), 2);
        }
        other => panic!("expected DefineButton2, got {other:?}"),
    }
    // DefineButtonCxform (23): id + CXFORM tail bytes.
    let mut payload3 = vec![8, 0];
    payload3.extend_from_slice(&[0xcf, 0xa0, 0x73]);
    assert_round_trip(23, &payload3, 10);
    // DefineButtonSound (17): all-zero sound chars.
    assert_exact(17, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0], 10);
    // No-script forms drop actions.
    let tag = resolve(34, &payload2, 10);
    let no_script = tag.get_data_no_script_bytes(10).expect("no-script bytes");
    let tag2 = resolve(34, &no_script, 10);
    match tag2 {
        ResolvedTag::DefineButton2(t) => assert!(t.actions.is_empty()),
        other => panic!("expected DefineButton2 no-script, got {other:?}"),
    }
}

#[test]
fn place_family_round_trip() {
    // PlaceObject (4) with CXFORM tail.
    let payload = [
        0x09, 0x00, 0x03, 0x00, 0x89, 0xa1, 0x87, 0x18, 0xcf, 0xa0, 0x73,
    ];
    assert_round_trip(4, &payload, 10);
    // PlaceObject (4) minimal: matrix-only bytes.
    let payload = [0x09, 0x00, 0x03, 0x00, 0x0a, 0xae, 0x80];
    assert_round_trip(4, &payload, 10);
    // PlaceObject2 (26) clip-actions raw records.
    let payload = [
        0x82, 0x02, 0x00, 0x09, 0x00, 0x00, 0x00, 0x80, 0x00, 0xaa, 0xbb,
    ];
    let tag = assert_round_trip(26, &payload, 10).0;
    match tag {
        ResolvedTag::PlaceObject2(t) => {
            let actions = t.clip_actions.clone().expect("clip actions");
            assert_eq!(actions.records_data.get_range_data(), vec![0xaa, 0xbb]);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    // PlaceObject3 (70) full layout (payload from the reader tests).
    let mut payload3: Vec<u8> = vec![0x66, 0x67, 0x07, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    payload3.extend_from_slice(b"hero\0");
    payload3.extend_from_slice(&[0x04, 0x00]);
    payload3.push(0x01);
    payload3.push(0x01);
    payload3.extend_from_slice(&[0; 8]);
    payload3.push(0x08);
    payload3.extend_from_slice(&[0x05, 0x01, 0x00]);
    payload3.extend_from_slice(&[1, 2, 3, 4]);
    assert_round_trip(70, &payload3, 10);
    // PlaceObject4 (94): same layout + AMF3 string
    // tail; the typed value re-encodes byte-identical.
    let mut payload4 = payload3.clone();
    payload4.extend_from_slice(&[0x06, 0x03, b'x']);
    let (tag, bytes4) = assert_round_trip(94, &payload4, 10);
    assert_eq!(
        bytes4, payload4,
        "PlaceObject4 AMF tail must re-encode verbatim"
    );
    match tag {
        ResolvedTag::PlaceObject4(t) => {
            let amf = t.amf_data.clone().expect("amf tail");
            assert_eq!(
                amf.get_value(),
                ffdec_lib::flash::importers::amf::amf3::ImportedValue::Amf(
                    ffdec_lib::flash::amf::amf3::Amf3Value::Str("x".to_string())
                )
            );
        }
        other => panic!("expected PlaceObject4, got {other:?}"),
    }
    // PlaceImagePrivate (85).
    let payload5 = [7, 0, 3, 0, 0x28, 0x45, 0xf1, 0x80];
    assert_round_trip(85, &payload5, 10);
}

#[test]
fn shape_family_round_trip() {
    // DefineShape (2) canonical payload from the reader tests.
    let payload = [
        0x0a, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11, 0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00,
    ];
    let tag = assert_round_trip(2, &payload, 10).0;
    match tag {
        ResolvedTag::DefineShape(t) => assert_eq!(t.shape_id, 10),
        other => panic!("expected DefineShape, got {other:?}"),
    }
    // DefineShape4 (83): writer-built (shapeNum 4 needs
    // LINESTYLE2 bodies the shape-1 payload lacks).
    {
        use ffdec_lib::flash::tags::define_shape4_tag::DefineShape4Tag;
        use ffdec_lib::flash::types::fill_style::FillStyle;
        use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
        use ffdec_lib::flash::types::line_style_array::LineStyleArray;
        use ffdec_lib::flash::types::line_style2::LineStyle2;
        use ffdec_lib::flash::types::rect::Rect;
        use ffdec_lib::flash::types::rgba::Rgba;
        use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
        use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
        use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
        let mut shape4 = DefineShape4Tag::new();
        shape4.shape_id = 10;
        shape4.shape_bounds = Rect::new(0, 100, 0, 100);
        shape4.edge_bounds = Rect::new(0, 50, 0, 50);
        shape4.shapes = ShapeWithStyle {
            fill_styles: FillStyleArray {
                fill_styles: vec![FillStyle {
                    fill_style_type: FillStyle::SOLID,
                    color: Some(Rgba::new(255, 0, 0, 255)),
                    ..FillStyle::default()
                }],
            },
            line_styles: LineStyleArray::V2(vec![LineStyle2 {
                width: 20,
                color: Some(Rgba::new(0, 0, 255, 255)),
                ..LineStyle2::default()
            }]),
            num_fill_bits: 0,
            num_line_bits: 0,
            shape_records: vec![ShapeRecord::End(EndShapeRecord::default())],
        };
        let resolved = ResolvedTag::DefineShape4(shape4);
        let bytes = resolved.get_data_bytes(10).expect("shape4 bytes");
        let tag = assert_round_trip(83, &bytes, 10).0;
        match tag {
            ResolvedTag::DefineShape4(t) => {
                assert_eq!(t.shape_id, 10);
                assert_eq!(t.shapes.fill_styles.fill_styles.len(), 1);
            }
            other => panic!("expected DefineShape4, got {other:?}"),
        }
    }
    // DefineMorphShape (46).
    let mut morph: Vec<u8> = vec![0x0f, 0x00];
    morph.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    morph.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    morph.extend_from_slice(&25u32.to_le_bytes());
    morph.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    morph.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 1, 2, 3, 4, 5, 6, 7, 8]);
    morph.extend_from_slice(&[0x11, 0x00]);
    morph.extend_from_slice(&[0x11, 0x00]);
    let tag = assert_round_trip(46, &morph, 10).0;
    match tag {
        ResolvedTag::DefineMorphShape(t) => assert_eq!(t.character_id, 15),
        other => panic!("expected DefineMorphShape, got {other:?}"),
    }
}
