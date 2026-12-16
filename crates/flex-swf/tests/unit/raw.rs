//! Borrowed raw-tag passthrough: header forms, round-trip identity
//! on synthetic SWFs, malformed truncation.

use flex_swf::raw::{HeaderForm, RawSwf, TagOut, TagReader, assemble, header_of};
use flex_swf::roundtrip::test_header;
use swf::Compression;

fn synthetic_tags() -> Vec<TagOut<'static>> {
    vec![
        TagOut::borrowed(1, HeaderForm::Short, &[]),
        TagOut::borrowed(82, HeaderForm::Short, &[1, 2, 3]),
        // Small payload forced long stays long.
        TagOut::borrowed(9, HeaderForm::Long, &[0xde, 0xad]),
        // Payload at/above 0x3f takes long form even when asked short.
        TagOut::owned(77, HeaderForm::Short, vec![0xabu8; 100]),
    ]
}

#[test]
fn assemble_parse_round_trip_preserves_forms_and_payloads() {
    let header = test_header(Compression::None);
    let bytes = assemble(&header, &synthetic_tags()).expect("assemble");
    let back = RawSwf::parse(&bytes).expect("re-parse");
    assert_eq!(back.len(), 4);
    let forms: Vec<HeaderForm> = back.tags().map(|t| t.form).collect();
    assert_eq!(
        forms,
        vec![
            HeaderForm::Short,
            HeaderForm::Short,
            HeaderForm::Long,
            HeaderForm::Long
        ]
    );
    let codes: Vec<u16> = back.tags().map(|t| t.code).collect();
    assert_eq!(codes, vec![1, 82, 9, 77]);
    assert_eq!(back.tag(1).payload, [1, 2, 3]);
    assert_eq!(back.tag(2).payload, [0xde, 0xad]);
    assert_eq!(back.tag(3).payload.len(), 100);
    // Offsets are header offsets in stream order; payload ranges
    // start right after each header.
    assert_eq!(back.tags[0].offset, 0);
    for loc in &back.tags {
        assert_eq!(loc.payload_range.start, loc.offset + loc.form.header_len());
    }
    // Re-assembling the borrowed form is byte-identical.
    let again = back.to_bytes().expect("re-assemble");
    assert_eq!(bytes, again);
}

#[test]
fn reader_streams_same_tags_as_index() {
    let header = test_header(Compression::None);
    let bytes = assemble(&header, &synthetic_tags()).expect("assemble");
    let sw = RawSwf::parse(&bytes).expect("parse");
    let streamed: Vec<(u16, HeaderForm, Vec<u8>, usize)> = TagReader::new(&sw.data)
        .map(|item| {
            let tag = item.expect("tag");
            (tag.code, tag.form, tag.payload.to_vec(), tag.offset)
        })
        .collect();
    let indexed: Vec<(u16, HeaderForm, Vec<u8>, usize)> = sw
        .tags()
        .map(|tag| (tag.code, tag.form, tag.payload.to_vec(), tag.offset))
        .collect();
    assert_eq!(streamed, indexed);
    assert_eq!(streamed.len(), 4);
    assert_eq!(streamed[0].3, 0);
}

#[test]
fn truncated_streams_are_errors_not_panics() {
    // One-byte remainder: truncated header.
    let mut reader = TagReader::new(&[0x40]);
    assert!(matches!(reader.next(), Some(Err(_))));
    // Long-form marker without the u32 length.
    let mut reader = TagReader::new(&[0xff, 0xff, 0x01]);
    assert!(matches!(reader.next(), Some(Err(_))));
    // Header promises 10 payload bytes, stream holds 2.
    let mut reader = TagReader::new(&[0x4a, 0x00, 0xaa, 0xbb]);
    assert!(matches!(reader.next(), Some(Err(_))));
    // Empty stream simply ends.
    let mut reader = TagReader::new(&[]);
    assert!(reader.next().is_none());
    // Oversized declared length is rejected before inflate.
    let huge = [b'C', b'W', b'S', 10, 0xff, 0xff, 0xff, 0xff];
    assert!(RawSwf::parse(&huge).is_err());
    assert!(header_of(&huge).is_err());
    // Garbage signature.
    assert!(RawSwf::parse(&[0x00; 32]).is_err());
}

#[test]
fn compressed_swf_borrowed_round_trip_preserves_payloads() {
    // Java `TagValues` fixes the tag codes written into the stream
    // (TagValues.java:130, 142) and `flash.swf.MovieEncoder` writes them
    // in order. Build a synthetic compressed stream and assert its
    // borrowed tags survive parse → reassemble unchanged.
    let header = test_header(Compression::Zlib);
    let bytes = assemble(&header, &synthetic_tags()).expect("assemble compressed");
    let sw = RawSwf::parse(&bytes).expect("parse compressed");
    let reassembled = sw.to_bytes().expect("reassemble borrowed");
    let back = RawSwf::parse(&reassembled).expect("re-parse reassembled");
    assert_eq!(back.len(), sw.len(), "tag count");
    for (a, b) in sw.tags().zip(back.tags()) {
        assert_eq!(a.code, b.code, "tag code at offset {}", a.offset);
        assert_eq!(a.form, b.form, "tag {} header form", a.code);
        assert_eq!(a.payload, b.payload, "tag {} payload", a.code);
        assert_eq!(a.offset, b.offset, "tag {} offset", a.code);
    }
    // Decompressed streams identical (container recompression aside).
    assert_eq!(back.data, sw.data);
}

#[test]
fn assemble_rejects_oversized_tag_code() {
    let header = test_header(Compression::None);
    let tags = vec![TagOut::borrowed(0x0400, HeaderForm::Short, &[])];
    assert!(assemble(&header, &tags).is_err());
}

/// Java `TagEncoder.isLongHeader` (`flash/swf/TagEncoder.java:280-315`)
/// forces the long tag header for the DefineBits family and
/// `stagSoundStreamBlock`, whatever the payload size: the image codes are
/// `stagDefineBits` 6, `stagDefineBitsLossless` 20, `stagDefineBitsJPEG2`
/// 21, `stagDefineBitsJPEG3` 35, `stagDefineBitsLossless2` 36
/// (`TagValues.java:34,54,55,76,77`) and sound-stream-block is 19
/// (`TagValues.java:51`). `raw::assemble` is this port's tag writer, so it
/// must apply the rule even when the caller asked for a short header;
/// every other tag keeps its requested short form.
#[test]
fn assemble_forces_java_long_header_for_image_and_sound_tags() {
    let header = test_header(Compression::None);
    for code in [6u16, 20, 21, 35, 36, 19] {
        let tags = vec![TagOut::borrowed(code, HeaderForm::Short, &[0x7f])];
        let bytes = assemble(&header, &tags).unwrap();
        let sw = RawSwf::parse(&bytes).unwrap();
        assert_eq!(sw.len(), 1, "code {code} tag count");
        assert_eq!(sw.tags[0].form, HeaderForm::Long, "code {code} header form");
        assert_eq!(sw.tag(0).payload, [0x7f], "code {code} payload");
        // Long header on the wire: code<<6 | 0x3f, then a u32 length.
        let word = u16::from_le_bytes([sw.data[0], sw.data[1]]);
        assert_eq!(word, (code << 6) | 0x3f, "code {code} header word");
        let len = u32::from_le_bytes([sw.data[2], sw.data[3], sw.data[4], sw.data[5]]);
        assert_eq!(len, 1, "code {code} long length");
    }
    // A normal tag asked short stays short (the Java `default` branch).
    let tags = vec![TagOut::borrowed(1, HeaderForm::Short, &[0x7f])];
    let bytes = assemble(&header, &tags).unwrap();
    let sw = RawSwf::parse(&bytes).unwrap();
    assert_eq!(
        sw.tags[0].form,
        HeaderForm::Short,
        "non-image tag stays short"
    );
}
