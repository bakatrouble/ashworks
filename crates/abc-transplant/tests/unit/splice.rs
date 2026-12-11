// SPDX-License-Identifier: LGPL-3.0-or-later
//! Container round trips: SWF framing and DoABC2 payload splitting.
//!
//! `parse_swf`/`write_swf` must preserve tag payloads byte-for-byte and
//! keep the long/short header form; `split_doabc2`/`join_doabc2` must round
//! trip flags, name, and ABC bytes. Tags stream borrowed: [`SwfReader`]
//! yields [`TagRef`]s over the decompressed buffer without copies.
use abc_transplant::splice::{
    join_doabc2, parse_swf, split_doabc2, write_swf, write_swf_tags, SwfReader, TagOut,
};
use std::borrow::Cow;

fn header() -> swf::Header {
    swf::Header::default_with_swf_version(14)
}

#[test]
fn parse_write_round_trip_keeps_payloads_and_header_form() {
    let big = vec![0xabu8; 100];
    let payloads: Vec<(u16, Vec<u8>, bool)> = vec![
        (1, vec![], false),
        (82, join_doabc2(0, b"frame2", &[1, 2, 3]), false),
        // Small payload forced into the long header form stays long.
        (9, vec![0xde, 0xad], true),
        // Payloads at/above 0x3f always take the long form.
        (77, big.clone(), false),
    ];
    let tags: Vec<TagOut<'_>> = payloads
        .iter()
        .map(|(code, payload, long)| TagOut {
            code: *code,
            payload: Cow::Borrowed(payload.as_slice()),
            long: *long,
        })
        .collect();
    let bytes = write_swf_tags(&header(), &tags).expect("write");
    let back = parse_swf(&bytes).expect("re-parse");
    assert_eq!(back.len(), 4);
    for (i, tag) in back.tags().enumerate() {
        assert_eq!(tag.code, payloads[i].0, "tag {i} code");
        assert_eq!(tag.payload, payloads[i].1, "tag {i} payload");
    }
    let forms: Vec<bool> = back.tags().map(|tag| tag.long).collect();
    assert_eq!(forms, vec![false, false, true, true]);

    // Writing the re-parsed container is byte-identical (idempotent).
    let again = write_swf(&back).expect("re-write");
    assert_eq!(bytes, again);
}

#[test]
fn reader_streams_borrowed_tags_without_copies() {
    let payloads: Vec<(u16, Vec<u8>, bool)> = vec![
        (1, vec![], false),
        (82, join_doabc2(1, b"frame1", &[9, 9]), false),
        (9, vec![0xde, 0xad], true),
    ];
    let tags: Vec<TagOut<'_>> = payloads
        .iter()
        .map(|(code, payload, long)| TagOut {
            code: *code,
            payload: Cow::Borrowed(payload.as_slice()),
            long: *long,
        })
        .collect();
    let bytes = write_swf_tags(&header(), &tags).expect("write");
    let sw = parse_swf(&bytes).expect("re-parse");
    // The streaming reader yields the same codes/payloads the index holds,
    // borrowing the single decompressed buffer.
    let streamed: Vec<(u16, Vec<u8>, bool)> = SwfReader::new(&sw.data)
        .map(|item| {
            let tag = item.expect("tag");
            (tag.code, tag.payload.to_vec(), tag.long)
        })
        .collect();
    let indexed: Vec<(u16, Vec<u8>, bool)> = sw
        .tags()
        .map(|tag| (tag.code, tag.payload.to_vec(), tag.long))
        .collect();
    assert_eq!(streamed, indexed);
    assert_eq!(streamed.len(), 3);
}

#[test]
fn doabc2_split_join_round_trip() {
    let cases: Vec<(u32, Vec<u8>, Vec<u8>)> = vec![
        (0, b"frame2".to_vec(), vec![1, 2, 3]),
        (1, b"frame1".to_vec(), vec![]),
        (0, vec![], vec![0xff]),
        (u32::MAX, b"pkg.Cls".to_vec(), vec![0u8; 64]),
    ];
    for (flags, name, abc) in &cases {
        let payload = join_doabc2(*flags, name, abc);
        let (got_flags, got_name, range) = split_doabc2(&payload).expect("split joined payload");
        assert_eq!(&got_flags, flags);
        assert_eq!(&got_name, name);
        assert_eq!(&payload[range], abc);
    }
}

#[test]
fn doabc2_split_rejects_truncated_payloads() {
    assert!(split_doabc2(&[]).is_err());
    assert!(split_doabc2(&[1, 2, 3]).is_err()); // flags truncated
    assert!(split_doabc2(&[0, 0, 0, 0, b'n', b'o']).is_err()); // unterminated
}
