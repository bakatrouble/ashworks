//! Direct tests for the Java bold/italic predicates
//! (`FontTranscoder.isBold/isItalic`, `FontFaceRule` statics and
//! instance overloads) exposed by `flex_media::embed_check`.
use flex_media::{
    FONT_FACE_BOLD, FONT_FACE_ITALIC, FONT_FACE_PLAIN, font_face_is_bold, font_face_is_italic,
    font_face_style, is_bold, is_bold_font_face_rule, is_italic, is_italic_font_face_rule,
};

#[test]
fn transcoder_predicates_match_java_statics() {
    // `FontTranscoder.isBold` (FontTranscoder.java:425-451): `bold`
    // prefix, else int >= 700; quotes are not stripped.
    for (value, want) in [
        (None, false),
        (Some("bold"), true),
        (Some("BOLD"), true),
        (Some(" bold "), true),
        (Some("boldish"), true),
        (Some("bold700"), true),
        (Some("700"), true),
        (Some("900"), true),
        (Some("+700"), true),
        (Some("699"), false),
        (Some("-700"), false),
        (Some("700.0"), false),
        (Some("999999999999999999999"), false),
        (Some("\"bold\""), false),
        (Some("\"700\""), false),
        (Some("normal"), false),
        (Some("bolder"), true),
        (Some(""), false),
    ] {
        assert_eq!(is_bold(value), want, "is_bold({value:?})");
    }
    // `FontTranscoder.isItalic` (FontTranscoder.java:453-465): equals
    // italic/oblique only; no prefix, no quote stripping.
    for (value, want) in [
        (None, false),
        (Some("italic"), true),
        (Some("ITALIC"), true),
        (Some(" italic "), true),
        (Some("oblique"), true),
        (Some("ObLiQuE"), true),
        (Some("italic2"), false),
        (Some("italics"), false),
        (Some("oblique2"), false),
        (Some("\"italic\""), false),
        (Some("\"oblique\""), false),
        (Some("normal"), false),
    ] {
        assert_eq!(is_italic(value), want, "is_italic({value:?})");
    }
}

#[test]
fn font_face_rule_predicates_strip_one_double_quote_pair() {
    // `FontFaceRule` statics (FontFaceRule.java:317-335, 344-377): one
    // leading `"` is stripped, then a trailing `"` when present.
    for (value, want) in [
        (None, false),
        (Some("\"bold\""), true),
        (Some("\"700\""), true),
        (Some("\"900\""), true),
        (Some("\"bold"), true),
        (Some("\"boldish\""), true),
        (Some("bold\""), true),  // startsWith("bold") needs no strip
        (Some("'bold'"), false), // single quotes are not stripped
        (Some("\"699\""), false),
        (Some("\"\""), false),
        (Some("\""), false),
    ] {
        assert_eq!(is_bold_font_face_rule(value), want, "bold {value:?}");
    }
    for (value, want) in [
        (None, false),
        (Some("\"italic\""), true),
        (Some("\"oblique\""), true),
        (Some("\"italic"), true),
        (Some("italic\""), false),
        (Some("'italic'"), false),
        (Some("\"italic2\""), false),
        (Some("\"italic\"x"), false),
    ] {
        assert_eq!(is_italic_font_face_rule(value), want, "italic {value:?}");
    }
}

#[test]
fn font_face_style_bitfield_uses_first_token_and_instance_overloads() {
    // `FontFaceRule.getFontStyle` (FontFaceRule.java:248-292) builds the
    // PLAIN/BOLD/ITALIC bitfield (FontFace.java:34-36) from the first
    // comma token of each descriptor; the instance overloads
    // (FontFaceRule.java:294-308) read the bits back.
    assert_eq!(FONT_FACE_PLAIN, 0);
    assert_eq!(FONT_FACE_BOLD, 1);
    assert_eq!(FONT_FACE_ITALIC, 2);
    assert_eq!(font_face_style(None, None), FONT_FACE_PLAIN);
    assert_eq!(font_face_style(Some("700"), Some("oblique")), 3);
    assert_eq!(font_face_style(Some("\"900\""), Some("\"italic\"")), 3);
    // First token only: a later bold/italic token is ignored.
    assert_eq!(
        font_face_style(Some("normal,700"), Some("normal,italic")),
        0
    );
    assert_eq!(
        font_face_style(Some("700,normal"), Some("italic,normal")),
        3
    );
    // Equals, not prefix: `italic2` is not italic; `oblique` is.
    assert_eq!(
        font_face_style(Some("699"), Some("italic2")),
        FONT_FACE_PLAIN
    );
    assert_eq!(
        font_face_style(Some("699"), Some("oblique")),
        FONT_FACE_ITALIC
    );
    for (bits, bold, italic) in [
        (0, false, false),
        (1, true, false),
        (2, false, true),
        (3, true, true),
    ] {
        assert_eq!(font_face_is_bold(bits), bold, "bold bits {bits}");
        assert_eq!(font_face_is_italic(bits), italic, "italic bits {bits}");
    }
}
