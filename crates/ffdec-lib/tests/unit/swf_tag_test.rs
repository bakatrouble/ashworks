// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-12 tests: ByteArrayRange, Tag data
//! core, TagStub header parsing (short/long/clamped
//! forms) and SWF header+tag-list parsing.

use std::sync::Arc;

use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::swf::parse_tag_list;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::tag::Tag;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::rect::Rect;

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[test]
fn byte_array_range_windows_and_hex() {
    let array: Arc<[u8]> = Arc::from(vec![0u8, 1, 2, 3, 4, 5]);
    let range = ByteArrayRange::range(array.clone(), 2, 3);
    assert_eq!(range.get_pos(), 2);
    assert_eq!(range.get_length(), 3);
    assert_eq!(range.get(0), 2);
    assert_eq!(range.get_range_data(), vec![2, 3, 4]);
    assert_eq!(range.get_range_data_at(1, 2), vec![3, 4]);
    assert_eq!(range.get_sub_range(1, 1).get_range_data(), vec![3]);

    let hex = ByteArrayRange::from_hex_string("0123ff").expect("valid hex");
    assert_eq!(hex.get_range_data(), vec![0x01, 0x23, 0xff]);
    // FLEX-240: malformed hex is a typed error.
    assert!(ByteArrayRange::from_hex_string("0xzz").is_err());
    assert_eq!(ByteArrayRange::empty().get_length(), 0);
}

#[test]
fn tag_fresh_defaults_modified() {
    let fresh = Tag::new(7, "Unknown", None);
    assert!(fresh.is_modified());
    assert_eq!(fresh.get_pos(), -1);
    assert_eq!(fresh.get_original_data_length(), 0);
    assert!(fresh.get_original_data().is_none());
    assert_eq!(fresh.get_name(), "Unknown");
    assert_eq!(fresh.to_string(), "Unknown");
}

#[test]
fn tag_original_range_accessors() {
    // Range: id 82 short header (word 0x1484) + 4 payload bytes.
    let mut data: Vec<u8> = tag_header_word(82, 4).to_vec();
    data.extend_from_slice(&[1, 2, 3, 4]);
    let range = ByteArrayRange::new(Arc::from(data));
    let mut tag = Tag::new(82, "Unresolved", Some(range));
    assert!(!tag.is_modified());
    assert!(!tag.can_undo());
    assert_eq!(tag.get_original_id(), 82);
    assert_eq!(tag.get_original_data_length(), 4);
    assert_eq!(tag.get_original_data(), Some(vec![1, 2, 3, 4]));
    assert_eq!(tag.get_pos(), 0);
    assert_eq!(tag.get_data_pos(), 2);
    tag.set_modified(true);
    assert!(tag.is_modified());
    assert!(tag.can_undo());
    tag.set_imported(true, false);
    assert!(tag.is_imported());
    assert!(tag.is_read_only());
    assert!(!tag.is_imported_deep());
}

#[test]
fn read_tag_stub_short_header() {
    // Short header: id 82, length 4.
    let mut bytes: Vec<u8> = tag_header_word(82, 4).to_vec();
    bytes.extend_from_slice(&[1, 2, 3, 4]);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    let stub = read_tag_stub(&data, &mut stream).unwrap();
    assert_eq!(stub.tag.id, 82);
    assert_eq!(stub.tag.get_tag_name(), "Unresolved");
    assert!(!stub.tag.force_write_as_long);
    assert_eq!(stub.get_data(), vec![1, 2, 3, 4]);
    assert_eq!(stub.get_name(), "Unresolved (tid: 82)");
    assert_eq!(stream.get_pos(), 6);
    let mut data_stream = stub.data_stream(&data);
    assert_eq!(data_stream.read_ui8().unwrap(), 1);
}

#[test]
fn read_tag_stub_long_header() {
    // Long header: id 9, UI32 length 70000.
    let mut bytes: Vec<u8> = tag_header_word(9, 0x3f).to_vec();
    bytes.extend_from_slice(&70000u32.to_le_bytes());
    bytes.extend(std::iter::repeat_n(7u8, 70000));
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    let stub = read_tag_stub(&data, &mut stream).unwrap();
    assert_eq!(stub.tag.id, 9);
    assert!(stub.tag.force_write_as_long);
    assert_eq!(stub.tag.get_original_data_length(), 70000);
    assert_eq!(stub.data_length, 70000);
    assert_eq!(stream.get_pos(), 70006);
}

#[test]
fn read_tag_stub_clamped_and_empty() {
    // Clamped: declared length 36, only 3 payload bytes remain.
    let mut bytes: Vec<u8> = tag_header_word(5, 36).to_vec();
    bytes.extend_from_slice(&[9, 9, 9]);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    let stub = read_tag_stub(&data, &mut stream).unwrap();
    assert_eq!(stub.data_length, 3);
    assert_eq!(stub.get_data(), vec![9, 9, 9]);

    // Empty stream errors.
    let empty: Arc<[u8]> = Arc::new([]);
    let mut stream = SwfInputStream::new(&empty);
    assert!(read_tag_stub(&empty, &mut stream).is_err());
}

#[test]
fn parse_tag_list_reads_header_fields_and_drops_end_tag() {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    // fileSize patched below.
    data.extend_from_slice(&0u32.to_le_bytes());
    // RECT (1,2,-1,3) nbits=5.
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    // frameRate UFIXED8 24.0 = 6144 = 0x1800 LE.
    data.extend_from_slice(&6144u16.to_le_bytes());
    // frameCount 2.
    data.extend_from_slice(&2u16.to_le_bytes());
    // DoABC-ish tag 82 len 4, then End tag.
    data.extend_from_slice(&tag_header_word(82, 4));
    data.extend_from_slice(&[1, 2, 3, 4]);
    data.extend_from_slice(&tag_header_word(0, 0));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());

    let parsed = parse_tag_list(&Arc::from(data)).unwrap();
    assert_eq!(parsed.header.version, 10);
    assert_eq!(
        parsed.display_rect,
        Rect {
            x_min: 1,
            x_max: 2,
            y_min: -1,
            y_max: 3,
            nbits: 5,
        }
    );
    assert_eq!(parsed.frame_rate, 24.0);
    assert_eq!(parsed.frame_count, 2);
    assert!(parsed.has_end_tag);
    assert_eq!(parsed.tags.len(), 1);
    let stub = &parsed.tags[0];
    assert_eq!(stub.tag.id, 82);
    assert_eq!(stub.tag.get_pos(), 16);
    assert_eq!(stub.tag.get_data_pos(), 18);
    assert_eq!(stub.get_data(), vec![1, 2, 3, 4]);

    // Truncated fixed header errors.
    assert!(parse_tag_list(&Arc::from(vec![b'F', b'W', b'S', 10, 8, 0, 0, 0])).is_err());
}
