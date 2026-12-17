// SPDX-License-Identifier: LGPL-3.0-or-later
//! JpegFixer port (FLEX-220 tags2 slice 13;
//! Java `helpers/JpegFixer.java:36-171`).

use ffdec_lib::flash::helpers::jpeg_fixer::{fix_jpeg, marker_has_length};

#[test]
fn jpeg_fixer_passthrough_cases() {
    assert_eq!(fix_jpeg(&[]), Vec::<u8>::new());
    assert_eq!(fix_jpeg(&[0xFF]), vec![0xFF]);
    assert_eq!(fix_jpeg(&[1, 2, 3]), vec![1, 2, 3]);
    assert_eq!(fix_jpeg(&[0xFF, 0xD8, 0x01]), vec![0xFF, 0xD8, 0x01]);
    // Trailing EOI is re-emitted at end of stream.
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD8, 0x01, 0xFF, 0xD9]),
        vec![0xFF, 0xD8, 0x01, 0xFF, 0xD9]
    );
    // FF00 byte stuffing passes through.
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD8, 0xFF, 0x00, 0x01]),
        vec![0xFF, 0xD8, 0xFF, 0x00, 0x01]
    );
}

#[test]
fn jpeg_fixer_removes_eoi_soi_and_extra_soi() {
    // Leading EOI+SOI+SOI header collapses to one SOI
    // (JpegFixer.java:59-99); a lone leading EOI+SOI
    // takes the proceed-as-is branch unchanged.
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD9, 0xFF, 0xD8, 0xFF, 0xD8, 0x01]),
        vec![0xFF, 0xD8, 0x01]
    );
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD9, 0xFF, 0xD8, 0x01]),
        vec![0xFF, 0xD9, 0xFF, 0xD8, 0x01]
    );
    // Mid-stream EOI+SOI pair (concatenated JPEGs).
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD8, 0x01, 0xFF, 0xD9, 0xFF, 0xD8, 0x02]),
        vec![0xFF, 0xD8, 0x01, 0x02]
    );
    // Second SOI without preceding EOI.
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD8, 0xFF, 0xD8, 0x01]),
        vec![0xFF, 0xD8, 0x01]
    );
    // EOI followed by a non-SOI marker re-emits the EOI.
    assert_eq!(
        fix_jpeg(&[0xFF, 0xD8, 0xFF, 0xD9, 0xFF, 0xE0, 0x00, 0x02]),
        vec![0xFF, 0xD8, 0xFF, 0xD9, 0xFF, 0xE0, 0x00, 0x02]
    );
}

#[test]
fn jpeg_fixer_segment_data_and_marker_lengths() {
    assert!(marker_has_length(0xE0));
    assert!(!marker_has_length(0));
    assert!(!marker_has_length(0xD8));
    assert!(!marker_has_length(0xD9));
    assert!(!marker_has_length(0xD0));
    assert!(!marker_has_length(0xD7));
    assert!(marker_has_length(0xC0));

    // Segment payload bytes (incl. FF D8) copy verbatim.
    let input = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0xFF, 0xD8, 0xFF, 0xD9];
    assert_eq!(fix_jpeg(&input), input);
}
