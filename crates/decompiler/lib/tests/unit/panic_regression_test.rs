// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthetic regression tests for malformed-input panic
//! hardening in the decompiler crates: crafted byte
//! streams that previously panicked (indexing, slicing,
//! capacity allocation, arithmetic) must surface typed
//! errors or clamped results instead. No corpus files.

use std::sync::Arc;

use ffdec_swf::amf::amf3::amf3_input_stream::{Amf3InputStream, Amf3ReadError};
use ffdec_swf::amf::amf3::marker;
use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::swf_input_stream::SwfInputStream;
use ffdec_swf::types::gfx::font_type::FontType;
use ffdec_swf::types::gfx::gfx_input_stream::GFxInputStream;

#[test]
fn amf3_string_reference_out_of_range_is_error() {
    // STRING marker, inline-bit clear, string index 5
    // with an empty string table.
    let mut input = Amf3InputStream::new(&[marker::STRING, 5 << 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_object_reference_out_of_range_is_error() {
    // XML_DOC marker, inline-bit clear, object index 3
    // with an empty object table.
    let mut input = Amf3InputStream::new(&[marker::XML_DOC, 3 << 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_traits_reference_out_of_range_is_error() {
    // OBJECT marker, inline object with traits-reference
    // index 2 and an empty traits table.
    let mut input = Amf3InputStream::new(&[marker::OBJECT, 0b0000_1001]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn amf3_vector_huge_count_short_payload_is_error() {
    // VECTOR_INT with inline count 0x0fff_ffff (U29 all
    // ones) and a fixed flag, then EOF: the element loop
    // must error on the first missing element without
    // trying to allocate for the declared count.
    let mut input = Amf3InputStream::new(&[marker::VECTOR_INT, 0xff, 0xff, 0xff, 0xff, 1]);
    let result = input.read_value();
    assert!(
        matches!(result, Err(Amf3ReadError::EndOfStream(_))),
        "expected end-of-stream error, got {result:?}"
    );
}

#[test]
fn gfx_font_huge_glyph_count_short_payload_is_error() {
    // Empty font name, zeroed flags/sizes, declared
    // glyph count u32::MAX, zero glyph bytes, then EOF.
    let mut data = vec![0u8];
    data.extend_from_slice(&[0u8; 10]);
    data.extend_from_slice(&u32::MAX.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    let mut stream = GFxInputStream::from_array(Arc::from(data));
    assert!(FontType::from_data(&mut stream).is_err());
}

#[test]
fn swf_stream_available_after_skip_past_end_is_zero() {
    let mut stream = SwfInputStream::new(&[1, 2, 3]);
    assert!(stream.skip_bytes_ex(10).is_err());
    assert_eq!(stream.available(), 0);
}

#[test]
fn byte_array_range_windows_clamp_to_backing_array() {
    let array: Arc<[u8]> = Arc::from(vec![1, 2, 3]);
    let range = ByteArrayRange::range(array.clone(), 10, 5);
    assert!(range.get_range_data().is_empty());
    let whole = ByteArrayRange::new(array);
    let sub = whole.get_sub_range(2, 100);
    assert_eq!(sub.get_range_data(), vec![3]);
    let beyond = whole.get_sub_range(100, 4);
    assert!(beyond.get_range_data().is_empty());
}
