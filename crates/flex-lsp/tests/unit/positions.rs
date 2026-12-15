//! Direct position-mapping tests (the protocol-level UTF-16
//! coverage lives in `diagnostics_sync`).

use flex_lsp::positions::{
    LspPosition, line_col_to_offset, offset_to_position, position_to_offset, range_at_offset,
};

#[test]
fn offset_to_position_counts_utf16_units() {
    // "a😀中b": a=1 unit, emoji=2, CJK=1.
    let text = "\u{61}\u{1F600}\u{4E2D}b";
    assert_eq!(offset_to_position(text, 0), LspPosition::new(0, 0));
    // Byte 1 is the emoji; char index 1.
    assert_eq!(offset_to_position(text, 1), LspPosition::new(0, 1));
    // Byte 5 is the CJK char (1 + 4); UTF-16 index 3.
    assert_eq!(offset_to_position(text, 5), LspPosition::new(0, 3));
    // Byte 8 is `b` (5 + 3); UTF-16 index 4.
    assert_eq!(offset_to_position(text, 8), LspPosition::new(0, 4));
    assert_eq!(offset_to_position(text, text.len()), LspPosition::new(0, 5));
}

#[test]
fn offset_to_position_handles_crlf_lines() {
    let text = "ab\r\n\u{1F600}x\n";
    // `x` is byte 4 (CRLF) + 4 (emoji) = 8, on line 1 at UTF-16 2.
    assert_eq!(offset_to_position(text, 8), LspPosition::new(1, 2));
}

#[test]
fn position_to_offset_round_trips_and_rejects_out_of_range() {
    let text = "a\u{1F600}\u{4E2D}b\nsecond";
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 3)),
        Some(5),
        "CJK char starts at UTF-16 3 / byte 5"
    );
    assert_eq!(position_to_offset(text, LspPosition::new(0, 5)), Some(9));
    assert_eq!(
        position_to_offset(text, LspPosition::new(1, 6)),
        Some(text.len())
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(0, 6)),
        None,
        "past line end"
    );
    assert_eq!(
        position_to_offset(text, LspPosition::new(2, 0)),
        None,
        "past last line"
    );
}

#[test]
fn position_inside_surrogate_pair_snaps_to_char_start() {
    let text = "\u{1F600}x";
    // UTF-16 1 is inside the emoji (units 0..2): snap to byte 0.
    assert_eq!(position_to_offset(text, LspPosition::new(0, 1)), Some(0));
    assert_eq!(position_to_offset(text, LspPosition::new(0, 2)), Some(4));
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
    let (start, end) = range_at_offset(text, 0);
    assert_eq!(
        (start, end),
        (LspPosition::new(0, 0), LspPosition::new(0, 2))
    );
    let (start, end) = range_at_offset(text, text.len());
    assert_eq!(start, end, "zero-width at EOF");
    assert_eq!(start, LspPosition::new(0, 3));
}
