#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; tag metrics are small"
)]
//! Static-text lowering tests (FLEX-64 follow-up 11): static text
//! publishes as embedded-glyph `DefineText2` (per-run records),
//! while dynamic text stays `DefineEditText` (covered in
//! `xfl_text`). Unresolved faces, justify, missing glyphs and
//! empty text gate loudly (no tags emitted).
//! Font-dependent cases skip-green on font-less boxes, following
//! the `font.rs` system-font precedent.

use super::xfl::{frame_with, layer_with, timeline_with};
use super::xfl_text::{symbol_with_text, text_element};

pub(super) fn sans_font_available() -> bool {
    ["Arial", "DejaVu Sans", "Liberation Sans", "Noto Sans"]
        .iter()
        .any(|family| flex_media::find_system_font(family, false, false).is_some())
}

pub(super) fn define_text2(lowerer: &flex_media::Lowerer<'_>) -> swf::Text {
    lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineText2(text) => Some(text.as_ref().clone()),
            _ => None,
        })
        .expect("DefineText2 tag")
}

fn embedded_font<'a>(lowerer: &'a flex_media::Lowerer<'a>, id: u16) -> &'a swf::Font<'a> {
    lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) if font.id == id => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag")
}

#[test]
fn static_single_run_lowers_define_text2_with_glyphs() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let symbol = symbol_with_text("Static", text_element(false, "Hello", "_sans", 60.0, 20.0));
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(
        !lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineEditText(_))),
        "static text must not emit DefineEditText"
    );
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 1);
    let record = &text.records[0];
    let font_id = record.font_id.expect("record font");
    let font = embedded_font(&lowerer, font_id);
    assert_eq!(font.version, 2, "embedded font is DefineFont2");
    for c in ['H', 'e', 'l', 'o'] {
        assert!(
            font.glyphs
                .iter()
                .any(|g| u32::from(g.code) == u32::from(c)),
            "font carries glyph for {c}"
        );
    }
    assert_hello_record(
        record,
        font,
        text.bounds.x_max,
        text.bounds.x_min,
        text.bounds.y_min,
        text.bounds.y_max,
    );
}

fn assert_hello_record(
    record: &swf::TextRecord,
    font: &swf::Font<'_>,
    x_max: swf::Twips,
    x_min: swf::Twips,
    y_min: swf::Twips,
    y_max: swf::Twips,
) {
    assert_eq!(record.glyphs.len(), 5);
    assert!(record.glyphs.iter().all(|g| g.advance > 0));
    assert!(
        record
            .glyphs
            .iter()
            .all(|g| (g.index as usize) < font.glyphs.len())
    );
    assert_eq!(record.height, Some(swf::Twips::new(240)));
    assert_eq!(
        record.color,
        Some(swf::Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255
        })
    );
    let advance_sum: i32 = record.glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(x_min, swf::Twips::ZERO);
    assert_eq!(x_max, swf::Twips::new(advance_sum));
    assert!(y_min.get() < 0, "bounds include ascent");
    assert!(y_max.get() > 0, "bounds include descent");
}

#[test]
fn static_multi_run_records_sequence_on_one_line() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let mut element = text_element(false, "AB", "_sans", 60.0, 20.0);
    let mut second = element.text.as_ref().unwrap().runs[0].clone();
    second.characters = "CD".to_string();
    second.fill_color = Some("#FF0000".to_string());
    second.size = Some(20.0);
    element.text.as_mut().unwrap().runs.push(second);
    let symbol = symbol_with_text("StaticMulti", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 2);
    let first_advance: i32 = text.records[0].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(text.records[0].glyphs.len(), 2);
    assert_eq!(text.records[1].glyphs.len(), 2);
    assert_eq!(
        text.records[1].x_offset,
        Some(swf::Twips::new(first_advance)),
        "second run continues the pen"
    );
    assert_eq!(text.records[0].height, Some(swf::Twips::new(240)));
    assert_eq!(text.records[1].height, Some(swf::Twips::new(400)));
    assert_eq!(text.records[1].color.map(|c| c.r), Some(255));
    assert_eq!(text.records[1].color.map(|c| c.g), Some(0));
}

#[test]
fn static_named_face_resolves_system_font() {
    if flex_media::find_system_font("DejaVu Sans", false, false).is_none() {
        eprintln!("skip: DejaVu Sans not installed on this box");
        return;
    }
    let symbol = symbol_with_text(
        "StaticNamed",
        text_element(false, "Hi", "DejaVu Sans", 40.0, 20.0),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records[0].glyphs.len(), 2);
}

#[test]
fn static_unresolved_and_unknown_alignment_gate() {
    let unresolved = symbol_with_text(
        "StaticUnresolved",
        text_element(false, "hi", "No Such Font Family XYZ", 10.0, 10.0),
    );
    let mut unknown = text_element(false, "hi", "_sans", 10.0, 10.0);
    unknown.text.as_mut().unwrap().runs[0].alignment = Some("start".to_string());
    let unknown = symbol_with_text("StaticUnknownAlign", unknown);
    let symbols = vec![unresolved, unknown];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(lowerer.symbol_sprite(symbol).is_none());
    }
    assert!(
        !lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineText2(_) | swf::Tag::DefineEditText(_))),
        "gated static text emits no text tags"
    );
}

#[test]
fn static_unresolvable_library_face_drops_element_not_document() {
    // XFL DOMFontItem carries a font name + embed ranges only,
    // no glyph outlines: when the named system face is absent,
    // the static element drops instead of gating the document
    // (the SDT round-trip boundary). The same face without a
    // library font item still gates. Item name differs from
    // the family runs carry (FFDec: `Fonts/Font 39` /
    // `Raleway Thin`), so matching must cover the family.
    let face = "No Such Library Face XYZ";
    let document = |with_font: bool| flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: if with_font {
            vec![flex_xfl::FontItem {
                name: Some("Fonts/Font 1".to_string()),
                raw_attrs: [("font".to_string(), face.to_string())].into(),
            }]
        } else {
            vec![]
        },
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(
                vec![text_element(false, "hi", face, 10.0, 10.0)],
                0,
                None,
            )],
        )])],
    };
    let dropped = {
        let doc = document(true);
        let mut lowerer = flex_media::Lowerer::new(&[]);
        let tags = lowerer
            .document_tags(&doc)
            .expect("library-face static drop keeps the document");
        !tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineText2(_) | swf::Tag::DefineFont2(_)))
    };
    assert!(dropped, "dropped element emits no text or font tags");
    let gates = {
        let plain = document(false);
        let mut gated = flex_media::Lowerer::new(&[]);
        gated.document_tags(&plain).is_none()
    };
    assert!(gates, "non-library unresolved face still gates");
}

#[test]
fn static_missing_glyph_and_empty_text_gate() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // U+10FFFE is a noncharacter: no system cmap maps it.
    let missing = symbol_with_text(
        "StaticMissing",
        text_element(false, "A\u{10FFFE}", "_sans", 40.0, 20.0),
    );
    let empty = symbol_with_text("StaticEmpty", text_element(false, "", "_sans", 40.0, 20.0));
    let symbols = vec![missing, empty];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(lowerer.symbol_sprite(symbol).is_none());
    }
    assert!(
        !lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineText2(_))),
        "gated static text emits no DefineText2"
    );
}

/// Scaled (ascent, descent) at the record height (240 twips
/// from the fixture's bitmapSize), read from the emitted
/// font tag layout so expectations track the resolved font.
fn scaled_font_metrics(lowerer: &flex_media::Lowerer<'_>) -> (i32, i32) {
    let font = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag");
    let layout = font.layout.as_ref().expect("font layout");
    let scale = |value: u16| (f64::from(value) * 240.0 / 1024.0).round() as i32;
    (scale(layout.ascent), scale(layout.descent))
}

fn y_offsets(text: &swf::Text) -> Vec<i32> {
    text.records
        .iter()
        .map(|r| r.y_offset.expect("y offset").get())
        .collect()
}

#[test]
fn static_multiline_explicit_newlines_layout() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let element = text_element(false, "AB\r\nCD\nEF", "_sans", 60.0, 20.0);
    let symbol = symbol_with_text("StaticLines", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    let (ascent, descent) = scaled_font_metrics(&lowerer);
    // Default leading 40 twips (lineSpacing absent = 2px).
    let advance = ascent + descent + 40;
    assert_eq!(text.records.len(), 3, "one record per line");
    assert_eq!(
        y_offsets(&text),
        vec![ascent, ascent + advance, ascent + 2 * advance]
    );
    for record in &text.records {
        assert_eq!(record.glyphs.len(), 2);
        assert_eq!(record.x_offset, Some(swf::Twips::ZERO));
    }
    assert_eq!(text.bounds.y_min, swf::Twips::new(-ascent));
    assert_eq!(text.bounds.y_max, swf::Twips::new(descent + 2 * advance));
    let widths: Vec<i32> = text
        .records
        .iter()
        .map(|r| r.glyphs.iter().map(|g| g.advance).sum())
        .collect();
    assert_eq!(
        text.bounds.x_max,
        swf::Twips::new(*widths.iter().max().unwrap())
    );
}

#[test]
fn static_blank_lines_advance_without_records() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let element = text_element(false, "\rA\n\nB", "_sans", 60.0, 20.0);
    let symbol = symbol_with_text("StaticBlank", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    let (ascent, descent) = scaled_font_metrics(&lowerer);
    let advance = ascent + descent + 40;
    assert_eq!(text.records.len(), 2, "only content lines emit records");
    assert_eq!(
        y_offsets(&text),
        vec![ascent + advance, ascent + 3 * advance]
    );
}

#[test]
fn static_run_starting_with_cr_breaks_line() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let mut element = text_element(false, "AB", "_sans", 60.0, 20.0);
    let mut second = element.text.as_ref().unwrap().runs[0].clone();
    second.characters = "\rCD".to_string();
    element.text.as_mut().unwrap().runs.push(second);
    let symbol = symbol_with_text("StaticRunBreak", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    let (ascent, descent) = scaled_font_metrics(&lowerer);
    assert_eq!(text.records.len(), 2);
    assert_eq!(y_offsets(&text), vec![ascent, 2 * ascent + descent + 40]);
    assert_eq!(text.records[1].x_offset, Some(swf::Twips::ZERO));
}

#[test]
fn static_center_and_right_alignment_offset_by_box() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    for (align, expected) in [("center", Offset::Center), ("right", Offset::Right)] {
        let mut element = text_element(false, "AB", "_sans", 40.0, 20.0);
        element.text.as_mut().unwrap().runs[0].alignment = Some(align.to_string());
        let symbol = symbol_with_text("StaticAlign", element);
        let symbols = vec![symbol];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            "{align} lowers"
        );
        let text = define_text2(&lowerer);
        assert_eq!(text.records.len(), 1);
        let line_width: i32 = text.records[0].glyphs.iter().map(|g| g.advance).sum();
        let box_twips = 40 * 20;
        let want = match expected {
            Offset::Center => (box_twips - line_width) / 2,
            Offset::Right => box_twips - line_width,
        };
        assert_eq!(
            text.records[0].x_offset,
            Some(swf::Twips::new(want)),
            "{align} offset = f(box 800, line width {line_width})"
        );
        assert_eq!(text.bounds.x_min, swf::Twips::new(want.min(0)));
        assert_eq!(text.bounds.x_max, swf::Twips::new(want + line_width));
    }
}

enum Offset {
    Center,
    Right,
}

#[test]
fn static_center_without_box_width_gates() {
    let mut element = text_element(false, "hi", "_sans", 0.0, 10.0);
    element.text.as_mut().unwrap().runs[0].alignment = Some("center".to_string());
    let symbol = symbol_with_text("StaticNoBox", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}
