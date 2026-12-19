// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-37 tests: GFX profile tags (1000-1009).

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
use ffdec_lib::flash::tags::resolve_tag::ResolvedTag;
use ffdec_lib::flash::tags::resolve_tag::resolve_tag;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;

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

#[expect(clippy::unwrap_used, reason = "short test strings always fit u8")]
fn netstring(s: &str) -> Vec<u8> {
    let mut v = vec![u8::try_from(s.len()).unwrap()];
    v.extend_from_slice(s.as_bytes());
    v
}

#[test]
fn gfx_gate_and_external_image() {
    // characterID 7, format 1, 64x32, export "img"
    // (short format: no file name).
    let mut payload: Vec<u8> = vec![0x07, 0x00, 0x01, 0x00, 0x40, 0x00, 0x20, 0x00];
    payload.extend_from_slice(&netstring("img"));

    // Non-GFX: Unknown fallback.
    match resolve_tag(&stub_for(1001, &payload)) {
        ResolvedTag::Unknown(_) => {}
        other => panic!("expected Unknown without gfx, got {other:?}"),
    }
    match resolve_gfx_tag(&stub_for(1001, &payload), false) {
        ResolvedTag::Unknown(_) => {}
        other => panic!("expected Unknown with gfx=false, got {other:?}"),
    }
    match resolve_gfx_tag(&stub_for(1001, &payload), true) {
        ResolvedTag::DefineExternalImage(tag) => {
            assert_eq!(tag.character_id, 7);
            assert_eq!(tag.bitmap_format, 1);
            assert_eq!(tag.target_width, 64);
            assert_eq!(tag.target_height, 32);
            assert!(tag.short_format);
            assert_eq!(tag.export_name, "img");
            assert!(tag.file_name.is_none());
        }
        other => panic!("expected DefineExternalImage, got {other:?}"),
    }
}

#[test]
fn exporter_info_old_version_offsets() {
    // version 0x100 (<0x10a: no flags), format 2,
    // prefix "pre", swf "main", offsets [100, 200].
    let mut payload: Vec<u8> = vec![0x00, 0x01, 0x02, 0x00];
    payload.extend_from_slice(&netstring("pre"));
    payload.extend_from_slice(&netstring("main"));
    payload.extend_from_slice(&2u16.to_le_bytes());
    payload.extend_from_slice(&100u32.to_le_bytes());
    payload.extend_from_slice(&200u32.to_le_bytes());
    match resolve_gfx_tag(&stub_for(1000, &payload), true) {
        ResolvedTag::ExporterInfo(tag) => {
            assert_eq!(tag.version, 0x100);
            assert_eq!(tag.flags, 0);
            assert_eq!(tag.bitmap_format, 2);
            assert_eq!(tag.prefix, "pre");
            assert_eq!(tag.swf_name, "main");
            assert_eq!(tag.code_offsets, vec![100, 200]);
        }
        other => panic!("expected ExporterInfo, got {other:?}"),
    }
}

#[test]
fn font_texture_info_lists() {
    // texture 3/1/2, file "tex", 128x64, pad 2,
    // nominal 16, one tex glyph (floats), one
    // font with one glyph index pair.
    let mut payload: Vec<u8> = vec![0x03, 0x00, 0x01, 0x00, 0x02, 0x00];
    payload.extend_from_slice(&netstring("tex"));
    payload.extend_from_slice(&[0x80, 0x00, 0x40, 0x00, 0x02, 0x10, 0x00]);
    payload.extend_from_slice(&1u16.to_le_bytes()); // numTexGlyphs
    for f in [0.0f32, 0.5, 1.0, 0.25, 2.0, 3.0] {
        payload.extend_from_slice(&f.to_le_bytes());
    }
    payload.extend_from_slice(&1u16.to_le_bytes()); // numFonts
    payload.extend_from_slice(&9u16.to_le_bytes()); // fontId
    payload.extend_from_slice(&1u16.to_le_bytes()); // numGlyphs
    payload.extend_from_slice(&4u16.to_le_bytes()); // indexInFont
    payload.extend_from_slice(&7u16.to_le_bytes()); // indexInTexture
    match resolve_gfx_tag(&stub_for(1002, &payload), true) {
        ResolvedTag::FontTextureInfo(tag) => {
            assert_eq!(tag.texture_id, 3);
            assert_eq!(tag.file_name, "tex");
            assert_eq!(tag.texture_width, 128);
            assert_eq!(tag.pad_pixels, 2);
            assert_eq!(tag.tex_glyphs.len(), 1);
            assert_eq!(tag.tex_glyphs[0].uv_bounds_top, 0.5);
            assert_eq!(tag.tex_glyphs[0].uv_origin_y, 3.0);
            assert_eq!(tag.fonts.len(), 1);
            assert_eq!(tag.fonts[0].font_id, 9);
            assert_eq!(tag.fonts[0].glyph_indices[0].index_in_texture, 7);
        }
        other => panic!("expected FontTextureInfo, got {other:?}"),
    }
}

#[test]
fn gradient_map_and_compacted_font_raw() {
    let mut payload: Vec<u8> = vec![0x03, 0x00];
    payload.extend_from_slice(&[5, 0, 9, 0, 12, 0]);
    match resolve_gfx_tag(&stub_for(1004, &payload), true) {
        ResolvedTag::DefineGradientMap(tag) => {
            assert_eq!(tag.indices, vec![5, 9, 12]);
        }
        other => panic!("expected DefineGradientMap, got {other:?}"),
    }

    // Garbage font blob: FontType parse fails (no NUL
    // terminator) -> resolver Error fallback (slice 6e-43;
    // valid blobs parse — see gfx_font_type_test).
    let payload = [0x08, 0x00, 0xaa, 0xbb, 0xcc];
    match resolve_gfx_tag(&stub_for(1005, &payload), true) {
        ResolvedTag::Error(_) => {}
        other => panic!("expected Error for garbage font blob, got {other:?}"),
    }
}
