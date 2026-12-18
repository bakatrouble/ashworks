//! Direct position-mapping tests (the protocol-level UTF-16
//! coverage lives in `diagnostics_sync`; negotiated-encoding
//! protocol coverage in `position_encodings`).

use flex_lsp::positions::{
    LspPosition, PositionEncoding, line_col_to_offset, negotiate_position_encoding,
    offset_to_position, position_to_offset, range_at_offset,
};
use serde_json::json;

const UTF_16: PositionEncoding = PositionEncoding::Utf16;

#[test]
fn offset_to_position_counts_utf16_units() {
    // "a😀中b": a=1 unit, emoji=2, CJK=1.
    let text = "\u{61}\u{1F600}\u{4E2D}b";
    assert_eq!(offset_to_position(text, 0, UTF_16), LspPosition::new(0, 0));
    // Byte 1 is the emoji; char index 1.
    assert_eq!(offset_to_position(text, 1, UTF_16), LspPosition::new(0, 1));
    // Byte 5 is the CJK char (1 + 4); UTF-16 index 3.
    assert_eq!(offset_to_position(text, 5, UTF_16), LspPosition::new(0, 3));
    // Byte 8 is `b` (5 + 3); UTF-16 index 4.
    assert_eq!(offset_to_position(text, 8, UTF_16), LspPosition::new(0, 4));
    assert_eq!(
        offset_to_position(text, text.len(), UTF_16),
        LspPosition::new(0, 5)
    );
}

#[test]
fn offset_to_position_counts_utf8_bytes_and_utf32_chars() {
    // Same text: byte offsets 0,1,5,8,9 for a/emoji/CJK/b/end.
    let text = "\u{61}\u{1F600}\u{4E2D}b";
    let utf8 = PositionEncoding::Utf8;
    assert_eq!(offset_to_position(text, 1, utf8), LspPosition::new(0, 1));
    assert_eq!(offset_to_position(text, 5, utf8), LspPosition::new(0, 5));
    assert_eq!(offset_to_position(text, 8, utf8), LspPosition::new(0, 8));
    assert_eq!(
        offset_to_position(text, text.len(), utf8),
        LspPosition::new(0, 9)
    );
    let utf32 = PositionEncoding::Utf32;
    assert_eq!(offset_to_position(text, 1, utf32), LspPosition::new(0, 1));
    assert_eq!(
        offset_to_position(text, 5, utf32),
        LspPosition::new(0, 2),
        "a + emoji"
    );
    assert_eq!(
        offset_to_position(text, 8, utf32),
        LspPosition::new(0, 3),
        "+ CJK"
    );
    assert_eq!(
        offset_to_position(text, text.len(), utf32),
        LspPosition::new(0, 4),
        "+ b"
    );
}

#[test]
fn offset_to_position_handles_crlf_lines() {
    let text = "ab\r\n\u{1F600}x\n";
    // `x` is byte 4 (CRLF) + 4 (emoji) = 8, on line 1 at UTF-16 2.
    assert_eq!(offset_to_position(text, 8, UTF_16), LspPosition::new(1, 2));
}

#[test]
fn position_to_offset_round_trips_and_rejects_out_of_range() {
    let text = "a\u{1F600}\u{4E2D}b\nsecond";
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 3), UTF_16),
        Some(5),
        "CJK char starts at UTF-16 3 / byte 5"
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 5), UTF_16),
        Some(9)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(1, 6), UTF_16),
        Some(text.len())
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 6), UTF_16),
        None,
        "past line end"
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(2, 0), UTF_16),
        None,
        "past last line"
    );
}

#[test]
fn position_to_offset_in_utf8_and_utf32() {
    let text = "a\u{1F600}\u{4E2D}b\nsecond";
    // UTF-8 columns are byte counts within the line.
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 5), PositionEncoding::Utf8),
        Some(5)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 8), PositionEncoding::Utf8),
        Some(8)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 9), PositionEncoding::Utf8),
        Some(9),
        "end of line 0 (before the newline)"
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 10), PositionEncoding::Utf8),
        None,
        "past line end in bytes"
    );
    // UTF-32 columns are char counts.
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 2), PositionEncoding::Utf32),
        Some(5)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 4), PositionEncoding::Utf32),
        Some(9)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 5), PositionEncoding::Utf32),
        None
    );
}

#[test]
fn position_round_trips_in_every_encoding() {
    let text = "a\u{1F600}\u{4E2D}b\n\u{1F600}x";
    let boundaries: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    for encoding in [PositionEncoding::Utf8, UTF_16, PositionEncoding::Utf32] {
        for offset in &boundaries {
            let position = offset_to_position(text, *offset, encoding);
            assert_eq!(
                position_to_offset(text, position, encoding),
                Some(*offset),
                "round-trip at byte {offset} in {encoding:?}"
            );
        }
    }
}

#[test]
fn position_inside_surrogate_pair_snaps_to_char_start() {
    let text = "\u{1F600}x";
    // UTF-16 1 is inside the emoji (units 0..2): snap to byte 0.
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 1), UTF_16),
        Some(0)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 2), UTF_16),
        Some(4)
    );
    // UTF-8 byte 2 is inside the emoji (bytes 0..4): same snap.
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 2), PositionEncoding::Utf8),
        Some(0)
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 4), PositionEncoding::Utf8),
        Some(4)
    );
}

#[test]
fn negotiate_picks_first_supported_client_preference() {
    let negotiate = |params: serde_json::Value| negotiate_position_encoding(&params);
    assert_eq!(
        negotiate(json!({})),
        PositionEncoding::Utf16,
        "absent -> UTF-16"
    );
    assert_eq!(
        negotiate(json!({"capabilities": {}})),
        PositionEncoding::Utf16,
        "no general capabilities -> UTF-16"
    );
    assert_eq!(
        negotiate(json!({"capabilities": {"general": {"positionEncodings": ["utf-8"]}}})),
        PositionEncoding::Utf8
    );
    assert_eq!(
        negotiate(
            json!({"capabilities": {"general": {"positionEncodings": ["utf-32", "utf-16"]}}})
        ),
        PositionEncoding::Utf32,
        "client order wins over server preference"
    );
    assert_eq!(
        negotiate(json!({"capabilities": {"general": {"positionEncodings": ["utf-7"]}}})),
        PositionEncoding::Utf16,
        "unsupported-only -> UTF-16 default"
    );
    assert_eq!(
        negotiate(json!({"capabilities": {"general": {"positionEncodings": []}}})),
        PositionEncoding::Utf16,
        "empty list -> UTF-16 default"
    );
    assert_eq!(
        negotiate(json!({"capabilities": {"general": {"positionEncodings": ["bogus", "utf-8"]}}})),
        PositionEncoding::Utf8,
        "unsupported entries are skipped"
    );
}

#[test]
fn line_col_to_offset_counts_chars_not_bytes() {
    let text = "\u{1F600}\u{4E2D}x\ny";
    // 1-based char columns: col 3 is `x` at byte 7.
    assert_eq!(line_col_to_offset(text, 1, 3), 7);
    // Column past the line end clamps to the line end (before \n).
    assert_eq!(line_col_to_offset(text, 1, 99), 8);
    assert_eq!(line_col_to_offset(text, 2, 1), 9);
    // Line past the text clamps to EOF.
    assert_eq!(line_col_to_offset(text, 9, 1), text.len());
}

#[test]
fn range_at_offset_covers_one_char_and_stops_at_eof() {
    let text = "\u{1F600}x";
    let (start, end) = range_at_offset(text, 0, UTF_16);
    assert_eq!(
        (start, end),
        (LspPosition::new(0, 0), LspPosition::new(0, 2))
    );
    let (start, end) = range_at_offset(text, text.len(), UTF_16);
    assert_eq!(start, end, "zero-width at EOF");
    assert_eq!(start, LspPosition::new(0, 3));
    // UTF-8: the emoji spans 4 columns; UTF-32: 1.
    assert_eq!(
        range_at_offset(text, 0, PositionEncoding::Utf8),
        (LspPosition::new(0, 0), LspPosition::new(0, 4))
    );
    assert_eq!(
        range_at_offset(text, 0, PositionEncoding::Utf32),
        (LspPosition::new(0, 0), LspPosition::new(0, 1))
    );
}
