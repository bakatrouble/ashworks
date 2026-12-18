//! Java probe adaptations for the resid slice: `FontBuilder`
//! advance/layout emission (`FontBuilder.java:152-175,255,
//! 283-352,358-443`) and FXG DOM attribute vocabulary
//! (`RectNode.java:183-272`, `GroupNode.java:150-162`,
//! `GroupDefinitionNode.java:150-175`).

use flex_media::font::{
    FontGlyphSet, FontOptions, GlyphOutline, Segment, advance_tag_units, to_swf_font,
    transcode_font,
};
use flex_media::fxg::validate_fxg;
use swf::{FontFlag, SwfStr};

fn glyph(character: char, advance_font_units: u16, segments: Vec<Segment>) -> GlyphOutline {
    let has_outline = !segments.is_empty();
    GlyphOutline {
        character,
        glyph_id: 1,
        advance_font_units,
        bbox_font_units: Some((0, 0, 10, 10)),
        segments,
        has_outline,
    }
}

fn synthetic_set() -> FontGlyphSet {
    FontGlyphSet {
        family: "Probe".to_string(),
        units_per_em: 1024,
        ascender: 800,
        descender: -200,
        line_gap: 100,
        num_glyphs: 2,
        is_bold: true,
        is_italic: false,
        has_cff: false,
        // Space first (Java `init` always adds it, :255), then 'A'.
        glyphs: vec![
            glyph(' ', 512, Vec::new()),
            glyph(
                'A',
                600,
                vec![Segment::Move(0.0, 0.0), Segment::Line(100.0, 0.0)],
            ),
        ],
        missing: Vec::new(),
    }
}

/// Java `FontBuilder.build` casts the glyph advance to the tag
/// table (`advanceTable[i] = (short)ge.advance`, :332): truncation,
/// not rounding, in EM-square units for DefineFont2 and twips
/// (x20) for DefineFont3.
#[test]
fn advance_truncates_like_java_cast_and_scales_for_font3() {
    let mut g = glyph('A', 3, Vec::new());
    // upem 2048: EM scale 0.5 -> 1.5 truncates to 1 (23-bit cast);
    // Font3 scale 10 -> 30 exactly.
    assert_eq!(advance_tag_units(&g, 2048, false), 1);
    assert_eq!(advance_tag_units(&g, 2048, true), 30);
    g.advance_font_units = 1000;
    assert_eq!(advance_tag_units(&g, 2048, false), 500);
    assert_eq!(advance_tag_units(&g, 2048, true), 10_000);
}

/// Java `init` copies face metrics/style onto the tag
/// (:175-194): bold/italic flags come from the face, layout is
/// present, and `build` writes an empty kerning table when
/// layout is present (:315-340). DefineFont2 scales metrics by
/// the EM square; DefineFont3 by twips (x20).
#[test]
fn to_swf_font_packs_flags_and_layout() {
    let set = synthetic_set();
    let holder = "Probe".to_string();
    let name = SwfStr::from_utf8_str(&holder);

    let font2 = to_swf_font(&set, name, 2);
    assert_eq!(font2.version, 2);
    assert!(font2.flags.contains(FontFlag::IS_BOLD));
    assert!(!font2.flags.contains(FontFlag::IS_ITALIC));
    assert!(font2.flags.contains(FontFlag::HAS_LAYOUT));
    let layout = font2.layout.expect("layout present");
    assert_eq!(
        (layout.ascent, layout.descent, layout.leading),
        (800, 200, 100)
    );
    assert!(layout.kerning.is_empty());

    let font3 = to_swf_font(&set, name, 3);
    assert_eq!(font3.version, 3);
    let layout3 = font3.layout.expect("layout present");
    assert_eq!(
        (layout3.ascent, layout3.descent, layout3.leading),
        (16_000, 4_000, 2_000)
    );
}

/// Java `build` writes `IDENTITY_RECT` bounds for every glyph
/// (:315-330) with code/advance tables in glyph order (:326-333).
#[test]
fn to_swf_font_writes_identity_bounds_and_advances() {
    let set = synthetic_set();
    let holder = "Probe".to_string();
    let name = SwfStr::from_utf8_str(&holder);

    let font2 = to_swf_font(&set, name, 2);
    assert_eq!(font2.glyphs.len(), 2);
    assert_eq!(font2.glyphs[0].code, ' ' as u16);
    assert_eq!(font2.glyphs[0].advance, 512);
    assert_eq!(font2.glyphs[1].code, 'A' as u16);
    assert_eq!(font2.glyphs[1].advance, 600);
    for g in &font2.glyphs {
        let bounds = g.bounds.expect("identity bounds written");
        assert_eq!(
            (
                bounds.x_min.get(),
                bounds.x_max.get(),
                bounds.y_min.get(),
                bounds.y_max.get()
            ),
            (0, 0, 0, 0),
            "IDENTITY_RECT"
        );
    }

    let font3 = to_swf_font(&set, name, 3);
    assert_eq!(font3.glyphs[1].advance, 12_000);
}

fn sdk_roboto() -> Vec<u8> {
    let p = format!(
        "{}{}",
        crate::manifest_dir().display(),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    );
    std::fs::read(p).expect("SDK Roboto-Regular.ttf fixture")
}

/// Java caller-charset path (`addCharset(char[])` :421-443 over the
/// codepoint-ordered `IntMap` glyph map, :66): duplicates collapse,
/// output is codepoint-sorted, the always-space lands first, and
/// unsupported chars are recorded missing rather than fatal
/// (`addChar` returns null for them, :446-467).
#[test]
fn caller_charset_dedups_sorts_and_records_missing() {
    let bytes = sdk_roboto();
    let t = transcode_font(
        &bytes,
        &FontOptions::default(),
        &['B', 'A', 'B', '\u{FFFE}'],
    )
    .expect("caller charset transcodes");
    let codes: Vec<u32> = t
        .set
        .glyphs
        .iter()
        .map(|g| u32::from(g.character))
        .collect();
    assert_eq!(codes, vec![0x20, 0x41, 0x42]);
    assert_eq!(t.set.missing, vec!['\u{FFFE}']);
}

const FXG_HEAD: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">";

/// Java `RectNode.setAttribute` accepts width/height plus
/// radiusX/radiusY and all eight per-corner radii
/// (`RectNode.java:183-272`); the Rust vocabulary carries the same
/// allow-list (`RECT_ATTRS`).
#[test]
fn fxg_rect_radius_attributes_validate() {
    let xml = format!(
        "{FXG_HEAD}<Rect width=\"10\" height=\"10\" radiusX=\"10\" radiusY=\"10\" \
         topLeftRadiusX=\"10\" topLeftRadiusY=\"10\" topRightRadiusX=\"10\" \
         topRightRadiusY=\"10\" bottomLeftRadiusX=\"10\" bottomLeftRadiusY=\"10\" \
         bottomRightRadiusX=\"10\" bottomRightRadiusY=\"10\" /></Graphic>"
    );
    let v = validate_fxg(xml.as_bytes()).expect("rect radii validate");
    assert_eq!(v.version, "2.0");
}

/// Java `GroupNode.setAttribute` accepts the four scaleGrid
/// distances and marks the grid defined (`GroupNode.java:141-162`);
/// the Rust vocabulary carries them in `GROUP_ATTRS` (the
/// scale-grid semantics themselves have no Rust DOM — recorded in
/// probe-adaptation.md).
#[test]
fn fxg_group_scale_grid_attributes_validate() {
    let xml = format!(
        "{FXG_HEAD}<Group scaleGridLeft=\"5\" scaleGridTop=\"5\" \
         scaleGridRight=\"5\" scaleGridBottom=\"5\" /></Graphic>"
    );
    assert!(validate_fxg(xml.as_bytes()).is_ok());
}
