//! Multi-run dynamic text pins: field format/font come
//! from the first run (FFDec export seeds run attrs from
//! the bound font/layout — the publish inverse); initial
//! HTML composes the landed per-run serializer. Bold/
//! italic variance and mixed library/device runs gate
//! (no evidenced HTML encoding; see `xfl_text`).

use super::xfl_text::{edit_text, symbol_with_text, text_element};
use super::xfl_text_named::{attrs, library_doc, sans_family};

fn multi_symbol(name: &str, runs: Vec<flex_xfl::TextRun>) -> flex_media::Lowerer<'static> {
    let mut element = text_element(true, "", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs = runs;
    let symbol = symbol_with_text(name, element);
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(vec![symbol].into_boxed_slice());
    let mut lowerer = flex_media::Lowerer::new(symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "{name} lowers"
    );
    lowerer
}

fn run(face: &str, chars: &str) -> flex_xfl::TextRun {
    flex_xfl::TextRun {
        characters: chars.to_string(),
        face: Some(face.to_string()),
        bitmap_size: Some(240.0),
        fill_color: Some("#FFFFFF".to_string()),
        ..Default::default()
    }
}

fn initial_html(lowerer: &flex_media::Lowerer<'_>) -> String {
    String::from_utf8_lossy(edit_text(lowerer).initial_text().unwrap().as_bytes()).into_owned()
}

#[test]
fn multi_run_format_uniform_merges_like_single_run() {
    // Two format-identical runs flow into ONE paragraph
    // (per-segment font tags, landed forms).
    let lowerer = multi_symbol("MUniform", vec![run("_sans", "AB"), run("_sans", "CD")]);
    let html = initial_html(&lowerer);
    assert_eq!(
        html,
        "<p align=\"left\"><font face=\"_sans\" size=\"12\" color=\"#FFFFFF\" \
         letterSpacing=\"0.000000\" kerning=\"1\">AB</font><font face=\"_sans\" \
         size=\"12\" color=\"#FFFFFF\" letterSpacing=\"0.000000\" kerning=\"1\">CD</font></p>"
    );
}

#[test]
fn multi_run_paragraph_alignment_and_face_variance() {
    // Per-run serializer composition: run 2's leading CR
    // opens its own (centered) paragraphs; field layout
    // alignment stays run 1's (left).
    let mut left = run("_sans", "AB");
    left.alignment = Some("left".to_string());
    let mut centered = run("Arial", "\rCD");
    centered.alignment = Some("center".to_string());
    let lowerer = multi_symbol("MAlign", vec![left, centered]);
    let html = initial_html(&lowerer);
    assert!(
        html.contains("<p align=\"left\"><font face=\"_sans\""),
        "{html}"
    );
    assert!(
        html.contains("<p align=\"center\"><font face=\"Arial\""),
        "{html}"
    );
    assert!(html.contains(">CD</font>"), "{html}");
    let edit = edit_text(&lowerer);
    assert_eq!(edit.layout().unwrap().align, swf::TextAlign::Left);
    // Field font binds the FIRST run's face.
    let bound = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) if Some(f.id) == edit.font_id() => Some(f.as_ref()),
            _ => None,
        })
        .expect("bound font");
    assert_eq!(bound.name.as_bytes(), "_sans".as_bytes());
}

#[test]
fn multi_run_bold_variance_gates_before_emission() {
    // Bold/italic have no HTML encoding in the landed
    // serializer (style lives on the bound font tag), so
    // style variance across runs would silently drop.
    let mut bold = run("Arial", "CD");
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    let mut element = text_element(true, "", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs = vec![run("Arial", "AB"), bold];
    let symbol = symbol_with_text("MBold", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn multi_run_mixed_library_and_device_gates() {
    // A library-embedded run mixed with device runs has no
    // evidenced binding rule: gate at document lowering.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let mut doc = library_doc(
        "_sans",
        "",
        attrs(&[("font", &family), ("embedRanges", "3")]),
    );
    doc.fonts[0].name = Some("MyLibFont".to_string());
    let mut second = run("MyLibFont", "5");
    doc.timelines[0].layers[0].frames[0].elements[0]
        .text
        .as_mut()
        .unwrap()
        .runs = vec![run("_sans", "AB"), second.clone()];
    second.characters.clear();
    let mut lowerer = flex_media::Lowerer::new(&[]);
    assert!(lowerer.document_tags(&doc).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn multi_run_uniform_library_face_lowers() {
    // All runs naming the same library font: field binds
    // the embedded font; HTML faces use the stripped name.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let mut doc = library_doc(
        "MyLibFont",
        "5",
        attrs(&[("font", &family), ("embedRanges", "3")]),
    );
    let mut second = run("MyLibFont", "7");
    second.bitmap_size = Some(240.0);
    doc.timelines[0].layers[0].frames[0].elements[0]
        .text
        .as_mut()
        .unwrap()
        .runs = vec![run("MyLibFont", "5"), second];
    let mut lowerer = flex_media::Lowerer::new(&[]);
    let tags = lowerer
        .document_tags(&doc)
        .expect("uniform library multi-run lowers");
    let font = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.as_ref()),
            _ => None,
        })
        .expect("embedded font");
    assert!(!font.glyphs.is_empty(), "embedded glyphs present");
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("edit text");
    assert_eq!(edit.font_id(), Some(font.id));
    let html = String::from_utf8_lossy(edit.initial_text().unwrap().as_bytes()).into_owned();
    assert!(html.contains("face=\"MyLibFont\""), "{html}");
    assert!(
        html.contains(">5</font>") && html.contains(">7</font>"),
        "{html}"
    );
}
