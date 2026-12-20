// SPDX-License-Identifier: LGPL-3.0-or-later
//! DoABC2 rebuild + container passthrough behaviour: the borrowed
//! raw-tag framing now lives in Apache `ash_swf::raw`; these tests
//! pin that untouched payloads and short/long header forms survive
//! a parse→assemble round trip, tag reading streams borrowed bytes,
//! and `split_doabc2`/`join_doabc2` round-trip flags/name/ABC.
use ash_swf::raw::{HeaderForm, RawSwf, TagOut, TagReader, assemble};
use ash_swf::roundtrip::test_header;
use ash_transplant_lib::doabc::{join_doabc2, split_doabc2};
use swf::Compression;

fn header() -> swf::Header {
    test_header(Compression::None)
}

#[test]
fn parse_write_round_trip_keeps_payloads_and_header_form() {
    let big = vec![0xabu8; 100];
    let payloads: Vec<(u16, Vec<u8>, HeaderForm)> = vec![
        (1, vec![], HeaderForm::Short),
        (82, join_doabc2(0, b"frame2", &[1, 2, 3]), HeaderForm::Short),
        // Small payload forced into the long header form stays long.
        (9, vec![0xde, 0xad], HeaderForm::Long),
        // Payloads at/above 0x3f always take the long form.
        (77, big.clone(), HeaderForm::Short),
    ];
    let tags: Vec<TagOut<'_>> = payloads
        .iter()
        .map(|(code, payload, form)| TagOut::borrowed(*code, *form, payload))
        .collect();
    let bytes = assemble(&header(), &tags).expect("assemble");
    let back = RawSwf::parse(&bytes).expect("re-parse");
    assert_eq!(back.len(), 4);
    for (i, tag) in back.tags().enumerate() {
        assert_eq!(tag.code, payloads[i].0, "tag {i} code");
        assert_eq!(tag.payload, payloads[i].1, "tag {i} payload");
    }
    // Retained exact forms: SWF tag header form is wire format —
    // short form cannot hold >=0x3f payloads, forced-long stays long.
    let forms: Vec<HeaderForm> = back.tags().map(|tag| tag.form).collect();
    assert_eq!(
        forms,
        vec![
            HeaderForm::Short,
            HeaderForm::Short,
            HeaderForm::Long,
            HeaderForm::Long
        ]
    );

    // Decode-back: writing the re-parsed container and re-parsing
    // yields the same codes/payloads/forms (encoder byte choices
    // beyond the header-form contract are not pinned).
    let again = back.to_bytes().expect("re-assemble");
    let twice = RawSwf::parse(&again).expect("re-parse of re-assemble");
    assert_eq!(twice.len(), 4);
    for (i, tag) in twice.tags().enumerate() {
        assert_eq!(tag.code, payloads[i].0, "tag {i} code after re-assemble");
        assert_eq!(
            tag.payload, payloads[i].1,
            "tag {i} payload after re-assemble"
        );
        assert_eq!(tag.form, forms[i], "tag {i} header form after re-assemble");
    }
}

#[test]
fn reader_streams_borrowed_tags_without_copies() {
    let payloads: Vec<(u16, Vec<u8>, HeaderForm)> = vec![
        (1, vec![], HeaderForm::Short),
        (82, join_doabc2(1, b"frame1", &[9, 9]), HeaderForm::Short),
        (9, vec![0xde, 0xad], HeaderForm::Long),
    ];
    let tags: Vec<TagOut<'_>> = payloads
        .iter()
        .map(|(code, payload, form)| TagOut::borrowed(*code, *form, payload))
        .collect();
    let bytes = assemble(&header(), &tags).expect("assemble");
    let sw = RawSwf::parse(&bytes).expect("re-parse");
    // The streaming reader yields the same codes/payloads/offsets
    // the index holds, borrowing the single decompressed buffer.
    let streamed: Vec<(u16, Vec<u8>, HeaderForm, usize)> = TagReader::new(&sw.data)
        .map(|item| {
            let tag = item.expect("tag");
            (tag.code, tag.payload.to_vec(), tag.form, tag.offset)
        })
        .collect();
    let indexed: Vec<(u16, Vec<u8>, HeaderForm, usize)> = sw
        .tags()
        .map(|tag| (tag.code, tag.payload.to_vec(), tag.form, tag.offset))
        .collect();
    assert_eq!(streamed, indexed);
    assert_eq!(streamed.len(), 3);
}

#[test]
fn doabc2_split_join_round_trip() {
    // Retained segment equality: DoABC2 payload wire format is
    // [flags LE u32][name NUL][ABC bytes] — split must recover all
    // three segments exactly for any such payload.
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
