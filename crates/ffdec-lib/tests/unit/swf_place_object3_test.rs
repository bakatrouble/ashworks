// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-24 tests: PlaceObject3.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use ffdec_lib::flash::tags::place_object3_tag::PlaceObject3Tag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::filters::filter::Filter;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;
use ffdec_lib::flash::types::rgba::Rgba;

#[allow(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[allow(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn place_object3_full_fields() {
    // flags1 0x66: clipDepth+name+matrix+character;
    // flags2 0x67: opaque+visible+cache+blend+filter.
    let mut payload: Vec<u8> = vec![0x66, 0x67, 0x07, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    payload.extend_from_slice(b"hero\0");
    payload.extend_from_slice(&[0x04, 0x00]); // clipDepth 4
    payload.push(0x01); // filter count 1
    payload.push(0x01); // blur filter id
    payload.extend_from_slice(&[0; 8]); // blurX/blurY FIXED 0
    payload.push(0x08); // passes 1, reserved 0
    payload.extend_from_slice(&[0x05, 0x01, 0x00]); // blend 5, cache 1, visible 0
    payload.extend_from_slice(&[1, 2, 3, 4]); // background RGBA
    match resolve_tag(&stub_for(70, &payload)) {
        ResolvedTag::PlaceObject3(tag) => assert_po3_fields(&tag),
        other => panic!("expected PlaceObject3, got {other:?}"),
    }
}

#[allow(clippy::unwrap_used, reason = "matrix/filters present by construction")]
fn assert_po3_fields(tag: &PlaceObject3Tag) {
    assert_po3_core(tag);
    assert_po3_extras(tag);
}

#[allow(clippy::unwrap_used, reason = "matrix present by construction")]
fn assert_po3_core(tag: &PlaceObject3Tag) {
    assert_eq!(tag.get_place_object_num(), 3);
    assert_eq!(tag.depth, 7);
    assert_eq!(tag.get_character_id(), 9);
    assert_eq!(tag.get_matrix().unwrap().translate_x, 10);
    assert_eq!(tag.get_instance_name(), Some("hero"));
    assert_eq!(tag.get_clip_depth(), 4);
    assert!(tag.place_flag_opaque_background);
    assert!(tag.place_flag_has_filter_list);
    let filters = tag.get_filters().unwrap();
    assert_eq!(filters.len(), 1);
    match &filters[0] {
        Some(Filter::Blur(f)) => assert_eq!(f.passes, 1),
        other => panic!("expected Blur filter, got {other:?}"),
    }
}

#[allow(clippy::unwrap_used, reason = "filters present by construction")]
fn assert_po3_extras(tag: &PlaceObject3Tag) {
    assert_eq!(tag.get_blend_mode(), 5);
    assert!(tag.cache_as_bitmap());
    assert_eq!(tag.get_bitmap_cache(), Some(1));
    assert!(!tag.bitmap_cache_bug);
    assert!(!tag.is_visible());
    assert_eq!(tag.get_visible(), Some(0));
    assert_eq!(tag.get_background_color(), Some(&Rgba::new(1, 2, 3, 4)));
    let mut needed: HashSet<i32> = HashSet::new();
    let mut classes: HashSet<String> = HashSet::new();
    tag.get_needed_characters(&mut needed, &mut classes);
    assert_eq!(needed, HashSet::from([9]));
    assert!(classes.is_empty());
}

#[test]
fn place_object3_class_name_variant() {
    // flags1 0x02 (character), flags2 0x08 (class
    // name): depth 3, className string, no char id.
    let mut payload: Vec<u8> = vec![0x02, 0x08, 0x03, 0x00];
    payload.extend_from_slice(b"com.example.Foo\0");
    match resolve_tag(&stub_for(70, &payload)) {
        ResolvedTag::PlaceObject3(tag) => {
            assert_eq!(tag.get_character_id(), -1);
            assert_eq!(tag.get_class_name(), Some("com.example.Foo"));
            let mut needed: HashSet<i32> = HashSet::new();
            let mut classes: HashSet<String> = HashSet::new();
            tag.get_needed_characters(&mut needed, &mut classes);
            assert_eq!(classes, HashSet::from(["com.example.Foo".to_string()]));
        }
        other => panic!("expected PlaceObject3, got {other:?}"),
    }
}

#[test]
fn place_object3_bitmap_cache_eof_bug() {
    // flags2 0x04 (cacheAsBitmap) but no cache byte.
    let payload = [0x00, 0x04, 0x01, 0x00];
    match resolve_tag(&stub_for(70, &payload)) {
        ResolvedTag::PlaceObject3(tag) => {
            assert!(tag.bitmap_cache_bug);
            assert_eq!(tag.bitmap_cache, 1);
            assert_eq!(tag.get_bitmap_cache(), Some(1));
        }
        other => panic!("expected PlaceObject3, got {other:?}"),
    }
}
