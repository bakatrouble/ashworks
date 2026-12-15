//! Java probe adaptations for `csswords-probe`: `Descriptor.convertColorName`
//! (`flash/css/Descriptor.java:57-225`) — the sixteen HTML 4 colors plus the
//! non-standard `magenta`/`cyan`/`halo*` extras, compared case-insensitively
//! (`equalsIgnoreCase`), `null` for anything else (including the empty
//! string, which the `length != 0` guard short-circuits).
//!
//! The probe's other half, `StyleParserErrorTranslator.getUserFriendlyErrror`,
//! has no Rust equivalent (see `docs/workflow/probe-adaptation.md`).

use flex_css::value::named_color;

#[test]
fn html_sixteen_colors_match_descriptor_table() {
    // `Descriptor.convertColorName`, one arm per HTML 4 color name.
    let expected = [
        ("black", "0x000000"),
        ("blue", "0x0000FF"),
        ("green", "0x008000"),
        ("gray", "0x808080"),
        ("silver", "0xC0C0C0"),
        ("lime", "0x00FF00"),
        ("olive", "0x808000"),
        ("white", "0xFFFFFF"),
        ("yellow", "0xFFFF00"),
        ("maroon", "0x800000"),
        ("navy", "0x000080"),
        ("red", "0xFF0000"),
        ("purple", "0x800080"),
        ("teal", "0x008080"),
        ("fuchsia", "0xFF00FF"),
        ("aqua", "0x00FFFF"),
    ];
    for (name, hex) in expected {
        assert_eq!(named_color(name), Some(hex), "{name}");
    }
}

#[test]
fn extras_and_case_variants_match_descriptor_table() {
    // Non-standard extras shared with `mx.styles.StyleManager.colorNames`
    // (`Descriptor.java` magenta/cyan/halo arms) and the probe's case
    // variants: every Java comparison is `equalsIgnoreCase`.
    let expected = [
        ("magenta", "0xFF00FF"),
        ("cyan", "0x00FFFF"),
        ("haloGreen", "0x80FF4D"),
        ("haloBlue", "0x009DFF"),
        ("haloOrange", "0xFFB600"),
        ("haloSilver", "0xAECAD9"),
        ("BLACK", "0x000000"),
        ("Blue", "0x0000FF"),
        ("GrEeN", "0x008000"),
        ("HALOORANGE", "0xFFB600"),
        ("HaLoBlUe", "0x009DFF"),
    ];
    for (name, hex) in expected {
        assert_eq!(named_color(name), Some(hex), "{name}");
    }
}

#[test]
fn unknown_empty_and_padded_names_miss() {
    // Java returns null for names outside the switch arms: alternate
    // spellings (`grey` for `gray`), unlisted color words, fragments,
    // the empty string (the `length != 0` guard), and padded names
    // (`equalsIgnoreCase` is an exact-length comparison).
    for name in [
        "grey",
        "orange",
        "pink",
        "transparent",
        "",
        "b",
        "halo",
        "haloPurple",
        "haloGreen ",
        " red",
        "redd",
    ] {
        assert_eq!(named_color(name), None, "{name:?}");
    }
}
