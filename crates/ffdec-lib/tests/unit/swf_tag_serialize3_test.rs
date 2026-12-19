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
fn text_font_family_round_trip() {
    // DefineText (11) canonical payload.
    let payload = [
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    let tag = assert_round_trip(11, &payload, 10).0;
    match tag {
        ResolvedTag::DefineText(t) => assert_eq!(t.character_id, 12),
        other => panic!("expected DefineText, got {other:?}"),
    }
    // DefineEditText (37) full layout.
    let mut edit: Vec<u8> = vec![0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0xc7, 0x6a, 0x09, 0x00];
    edit.extend_from_slice(&100u16.to_le_bytes());
    edit.extend_from_slice(&[255, 0, 0, 128]);
    edit.extend_from_slice(&42u16.to_le_bytes());
    edit.push(2);
    edit.extend_from_slice(&10u16.to_le_bytes());
    edit.extend_from_slice(&20u16.to_le_bytes());
    edit.extend_from_slice(&5u16.to_le_bytes());
    edit.extend_from_slice(&(-3i16).to_le_bytes());
    edit.extend_from_slice(b"myVar\0");
    edit.extend_from_slice(b"Hello\0");
    let tag = assert_round_trip(37, &edit, 10).0;
    match tag {
        ResolvedTag::DefineEditText(t) => {
            assert_eq!(t.variable_name, "myVar");
            assert_eq!(t.initial_text.as_deref(), Some("Hello"));
        }
        other => panic!("expected DefineEditText, got {other:?}"),
    }
    // DefineFont (10): id 5, offsets [4, 6], two end-record shapes.
    let payload = [0x05, 0x00, 0x04, 0x00, 0x06, 0x00, 0x11, 0x00, 0x11, 0x00];
    assert_round_trip(10, &payload, 10);
    // DefineFont4 (91).
    let mut font4: Vec<u8> = vec![0x06, 0x00, 0x05];
    font4.extend_from_slice(b"Embedded\0");
    font4.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    assert_exact(91, &font4, 10);
    // DefineFontName (88).
    let mut name: Vec<u8> = vec![6, 0];
    name.extend_from_slice(b"Name\0");
    name.extend_from_slice(b"(c) me\0");
    assert_exact(88, &name, 10);
    // DefineFontAlignZones (73): id, hint/reserved byte, one zone record (empty data + masks).
    // UB2 hint=1, UB6 reserved=0 -> 0b01000000 = 0x40; then zone: count0, UB6 0 + maskY0 maskX1 -> bits 000000 0 1 padded -> 0x01... reader aligns after record.
    let payload = [6, 0, 0x40, 0x00, 0x01];
    let tag = assert_round_trip(73, &payload, 10).0;
    match tag {
        ResolvedTag::DefineFontAlignZones(t) => assert_eq!(t.zone_table.len(), 1),
        other => panic!("expected DefineFontAlignZones, got {other:?}"),
    }
    // DefineFontInfo (13): narrow codes.
    let mut info: Vec<u8> = vec![6, 0, 1, b'F', 0x04];
    info.extend_from_slice(&[65, 66]);
    assert_round_trip(13, &info, 10);
}

#[test]
fn sprite_action_assets_round_trip() {
    // DefineSprite (39): spriteId 7, frameCount 1, ShowFrame, DoAction(raw), End.
    let mut sprite: Vec<u8> = vec![7, 0, 1, 0];
    // ShowFrame short header: (1 << 6) | 0 = 0x40,0x00
    sprite.extend_from_slice(&[0x40, 0x00]);
    // DoAction (12) payload [0x96, 0x05, 0x00]: header (12<<6)|3 = 0x0300|3 -> bytes 0x03,0x03
    sprite.extend_from_slice(&[0x03, 0x03, 0x96, 0x05, 0x00]);
    // End (0): 0x00,0x00
    sprite.extend_from_slice(&[0x00, 0x00]);
    let tag = assert_round_trip(39, &sprite, 10).0;
    match tag {
        ResolvedTag::DefineSprite(t) => {
            assert_eq!(t.sprite_id, 7);
            assert_eq!(t.sub_tags.len(), 2);
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
    // No-script sprite drops the DoAction sub-tag.
    let tag = resolve(39, &sprite, 10);
    let no_script = tag
        .get_data_no_script_bytes(10)
        .expect("sprite no-script bytes");
    let tag2 = resolve(39, &no_script, 10);
    match tag2 {
        ResolvedTag::DefineSprite(t) => assert_eq!(t.sub_tags.len(), 1),
        other => panic!("expected DefineSprite no-script, got {other:?}"),
    }
    // DoABC (72) minimal valid ABC (minor 16/major 46, empty pools).
    let abc_bytes: Vec<u8> = vec![
        16, 0, 46, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0,
    ];
    assert_round_trip(72, &abc_bytes, 10); // model re-encode: stable, not byte-exact
    // DoABC2 (82): flags UI32 + name + abc bytes.
    let mut abc2: Vec<u8> = Vec::new();
    abc2.extend_from_slice(&1u32.to_le_bytes());
    abc2.extend_from_slice(b"pkg\0");
    abc2.extend_from_slice(&abc_bytes);
    assert_round_trip(82, &abc2, 10);
    // DoAction (12) raw.
    assert_exact(12, &[0x96, 0x05, 0x00], 10);
    // DoInitAction (59): spriteId + raw.
    assert_exact(59, &[9, 0, 0x00], 10);
    // DefineBinaryData (87): id + reserved UI32 + data.
    let mut bin: Vec<u8> = vec![3, 0];
    bin.extend_from_slice(&0u32.to_le_bytes());
    bin.extend_from_slice(b"DATA");
    assert_exact(87, &bin, 10);
    // DefineScalingGrid (78): id + RECT.
    let mut grid: Vec<u8> = vec![5, 0];
    grid.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    assert_round_trip(78, &grid, 10);
    // ExportAssets (56) / SymbolClass (76): count + (id, name) pairs.
    let mut assets: Vec<u8> = vec![2, 0];
    assets.extend_from_slice(&[10, 0]);
    assets.extend_from_slice(b"one\0");
    assets.extend_from_slice(&[11, 0]);
    assets.extend_from_slice(b"two\0");
    assert_exact(56, &assets, 10);
    assert_exact(76, &assets, 10);
    // ImportAssets (57): url + pairs.
    let mut import: Vec<u8> = Vec::new();
    import.extend_from_slice(b"lib.swf\0");
    import.extend_from_slice(&assets);
    assert_exact(57, &import, 10);
    // ImportAssets2 (71) without digest.
    let mut import2: Vec<u8> = Vec::new();
    import2.extend_from_slice(b"lib.swf\0");
    import2.push(1); // downloadNow
    import2.push(0); // no digest
    import2.extend_from_slice(&assets);
    assert_exact(71, &import2, 10);
    // DefineSceneAndFrameLabelData (86): encoded U32 counts.
    // scenes: count1 offset5 name "s1"; frames: count1 num2 name "f1".
    let payload = [1, 5, b's', b'1', 0, 1, 2, b'f', b'1', 0];
    let tag = assert_exact(86, &payload, 10);
    match tag {
        ResolvedTag::DefineSceneAndFrameLabelData(t) => {
            assert_eq!(t.scene_names, vec!["s1".to_string()]);
            assert_eq!(t.frame_names, vec!["f1".to_string()]);
        }
        other => panic!("expected SceneAndFrameLabelData, got {other:?}"),
    }
    // CSMSettings (74): textId, flags byte, two FLOATs, reserved2.
    // flags: useFlashType UB2=1, gridFit UB3=2, reserved UB3=0 -> 01 010 000 = 0x48.
    let mut csm: Vec<u8> = vec![9, 0, 0x48];
    csm.extend_from_slice(&1.5f32.to_le_bytes());
    csm.extend_from_slice(&2.5f32.to_le_bytes());
    csm.push(7);
    assert_exact(74, &csm, 10);
}

#[test]
fn gfx_simple_family_round_trip() {
    use ffdec_lib::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
    fn resolve_gfx(id: i32, payload: &[u8]) -> ResolvedTag {
        let stub = stub_for(id, payload);
        let tag = resolve_gfx_tag(&stub, true);
        assert!(
            !matches!(tag, ResolvedTag::Error(_)),
            "gfx tag id {id} failed to resolve"
        );
        tag
    }
    fn assert_gfx_stable(id: i32, payload: &[u8]) -> Vec<u8> {
        let tag = resolve_gfx(id, payload);
        let bytes1 = tag.get_data_bytes(3).expect("gfx serialization");
        let tag2 = resolve_gfx(id, &bytes1);
        let bytes2 = tag2.get_data_bytes(3).expect("gfx reserialization");
        assert_eq!(bytes1, bytes2, "gfx tag id {id} not stable");
        bytes1
    }
    // DefineGradientMap (1004).
    let mut payload: Vec<u8> = vec![0x03, 0x00];
    payload.extend_from_slice(&[5, 0, 9, 0, 12, 0]);
    let bytes = assert_gfx_stable(1004, &payload);
    assert_eq!(bytes, payload);
    // DefineExternalGradient (1003).
    let mut grad: Vec<u8> = vec![4, 0, 1, 0, 0x20, 0x00];
    grad.push(3);
    grad.extend_from_slice(b"grad");
    let bytes = assert_gfx_stable(1003, &grad);
    assert_eq!(bytes, grad);
    // ExporterInfo (1000) version >= 0x10a with code offsets.
    let mut info: Vec<u8> = Vec::new();
    info.extend_from_slice(&0x10au16.to_le_bytes());
    info.extend_from_slice(&3u32.to_le_bytes()); // flags
    info.extend_from_slice(&5u16.to_le_bytes()); // bitmapFormat
    info.push(2);
    info.extend_from_slice(b"px"); // prefix netstring
    info.push(4);
    info.extend_from_slice(b"name"); // swfName
    info.extend_from_slice(&2u16.to_le_bytes());
    info.extend_from_slice(&100u32.to_le_bytes());
    info.extend_from_slice(&200u32.to_le_bytes());
    let bytes = assert_gfx_stable(1000, &info);
    assert_eq!(bytes, info);
    // DefineSubImage (1008).
    let payload = [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0];
    let bytes = assert_gfx_stable(1008, &payload);
    assert_eq!(bytes, payload);
}

#[test]
fn write_tag_with_matrix_and_clone_undo() {
    use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
    use ffdec_lib::flash::types::matrix::Matrix;
    // PlaceObject2 (26): character + matrix flags.
    // flags 0x06: matrix+character (MSB-first bit order)
    let payload = [0x06, 0x02, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    let mut tag = resolve(26, &payload, 10);
    let replacement = Matrix {
        translate_x: 777,
        translate_y: -5,
        ..Matrix::default()
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    tag.write_tag_with_matrix(&mut sos, &replacement)
        .expect("writeTagWithMatrix");
    let bytes = sos.finish();
    // Original tag state untouched by the substituted write.
    match &tag {
        ResolvedTag::PlaceObject2(t) => {
            assert_ne!(t.matrix.clone().unwrap_or_default().translate_x, 777);
            assert!(!t.tag.is_modified());
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    let reparsed = resolve(26, &bytes[2..], 10);
    match reparsed {
        ResolvedTag::PlaceObject2(t) => {
            assert_eq!(t.matrix.expect("matrix").translate_x, 777);
        }
        other => panic!("expected PlaceObject2 reparsed, got {other:?}"),
    }
    // clone_tag round-trips through serialization.
    let cloned = tag.clone_tag(10).expect("clone");
    assert_eq!(
        cloned.get_data_bytes(10).expect("clone bytes"),
        tag.get_data_bytes(10).expect("orig bytes")
    );
    // undo restores the originally parsed fields.
    match &mut tag {
        ResolvedTag::PlaceObject2(t) => {
            t.depth = 42;
            t.tag.set_modified(true);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    assert!(tag.undo(10).expect("undo"));
    match tag {
        ResolvedTag::PlaceObject2(t) => {
            assert_eq!(t.depth, 2);
            assert!(!t.tag.is_modified());
        }
        other => panic!("expected PlaceObject2 after undo, got {other:?}"),
    }
    // Unsupported variant errors like the Java abstract method's absence.
    let mut other_tag = resolve(9, &[1, 2, 3], 10);
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    assert!(
        other_tag
            .write_tag_with_matrix(&mut sos, &replacement)
            .is_err()
    );
}
