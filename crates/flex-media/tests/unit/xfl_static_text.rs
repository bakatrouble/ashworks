//! Static-text lowering tests (FLEX-64 follow-up 11): static text
//! publishes as embedded-glyph `DefineText2` (per-run records),
//! while dynamic text stays `DefineEditText` (covered in
//! `xfl_text`). Unresolved faces, newlines, non-left alignment,
//! missing glyphs and empty text gate loudly (no tags emitted).
//! Font-dependent cases skip-green on font-less boxes, following
//! the `font.rs` system-font precedent.

use super::xfl_text::{symbol_with_text, text_element};

fn sans_font_available() -> bool {
    ["Arial", "DejaVu Sans", "Liberation Sans", "Noto Sans"]
        .iter()
        .any(|family| flex_media::find_system_font(family, false, false).is_some())
}

fn define_text2(lowerer: &flex_media::Lowerer<'_>) -> swf::Text {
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
fn static_unresolved_newline_and_nonleft_alignment_gate() {
    let unresolved = symbol_with_text(
        "StaticUnresolved",
        text_element(false, "hi", "No Such Font Family XYZ", 10.0, 10.0),
    );
    let mut newline = text_element(false, "a\nb", "_sans", 10.0, 20.0);
    newline.text.as_mut().unwrap().runs[0].alignment = Some("left".to_string());
    let newline = symbol_with_text("StaticNewline", newline);
    let mut centered = text_element(false, "hi", "_sans", 10.0, 10.0);
    centered.text.as_mut().unwrap().runs[0].alignment = Some("center".to_string());
    let centered = symbol_with_text("StaticCentered", centered);
    let symbols = vec![unresolved, newline, centered];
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
