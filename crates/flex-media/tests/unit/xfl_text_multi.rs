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
fn multi_run_bold_variance_encodes_b_tag() {
    // Plain field run, bold later run: TLF exporter form
    // <font><b>segment</b></font> (FONT>B>I nesting).
    let mut bold = run("Arial", "CD");
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    let lowerer = multi_symbol("MBold", vec![run("Arial", "AB"), bold]);
    let html = initial_html(&lowerer);
    assert!(html.contains(">AB</font>"), "{html}");
    assert!(html.contains("<b>CD</b></font>"), "{html}");
}

#[test]
fn multi_run_bold_italic_variance_nests_b_over_i() {
    let mut both = run("Arial", "CD");
    both.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    both.raw_attrs
        .insert("italic".to_string(), "true".to_string());
    let lowerer = multi_symbol("MBoldItalic", vec![run("Arial", "AB"), both]);
    let html = initial_html(&lowerer);
    assert!(html.contains("<b><i>CD</i></b></font>"), "{html}");
}

#[test]
fn multi_run_unbold_variance_gates_before_emission() {
    // No HTML form clears the field's bold (TLF importer
    // only sets BOLD; no un-bold tag exists): a plain run
    // after a bold field run cannot be encoded -> gate.
    let mut bold = run("Arial", "AB");
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    let mut element = text_element(true, "", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs = vec![bold, run("Arial", "CD")];
    let symbol = symbol_with_text("MUnbold", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn multi_run_mixed_device_and_library_lowers() {
    // Device field run + library segment: the embedded
    // font char is emitted (player resolves HTML faces by
    // name against embedded chars / device substitution).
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
    doc.timelines[0].layers[0].frames[0].elements[0]
        .text
        .as_mut()
        .unwrap()
        .runs = vec![run("_sans", "AB"), run("MyLibFont", "5")];
    let mut lowerer = flex_media::Lowerer::new(&[]);
    let tags = lowerer.document_tags(&doc).expect("mixed lowers");
    let embedded = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(f) if !f.glyphs.is_empty() => Some(f.as_ref()),
            _ => None,
        })
        .expect("embedded library font emitted");
    assert_eq!(embedded.name.as_bytes(), "MyLibFont".as_bytes());
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("edit text");
    assert_ne!(
        edit.font_id(),
        Some(embedded.id),
        "field binds the device run, not the library char"
    );
    let html = String::from_utf8_lossy(edit.initial_text().unwrap().as_bytes()).into_owned();
    assert!(html.contains("face=\"_sans\""), "{html}");
    assert!(html.contains("face=\"MyLibFont\""), "{html}");
}

#[test]
fn multi_run_library_bold_variance_emits_bold_variant() {
    // Same library face plain then bold: both embedded
    // variants emit (player selects by name+weight);
    // bold segment rides <b>.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    if flex_media::find_system_font(&family, true, false).is_none() {
        eprintln!("skip: no bold face for {family} on this box");
        return;
    }
    let mut doc = library_doc(
        "MyLibFont",
        "5",
        attrs(&[("font", &family), ("embedRanges", "3")]),
    );
    let mut bold = run("MyLibFont", "7");
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    doc.timelines[0].layers[0].frames[0].elements[0]
        .text
        .as_mut()
        .unwrap()
        .runs = vec![run("MyLibFont", "5"), bold];
    let mut lowerer = flex_media::Lowerer::new(&[]);
    let tags = lowerer
        .document_tags(&doc)
        .expect("library bold variance lowers");
    let fonts: Vec<&swf::Font<'_>> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(fonts.len(), 2, "plain + bold embedded variants");
    assert!(
        fonts
            .iter()
            .any(|f| f.flags.contains(swf::FontFlag::IS_BOLD)),
        "bold variant carries IS_BOLD"
    );
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("edit text");
    let html = String::from_utf8_lossy(edit.initial_text().unwrap().as_bytes()).into_owned();
    assert!(html.contains("<b>7</b></font>"), "{html}");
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

fn anchored(
    mut run: flex_xfl::TextRun,
    url: Option<&str>,
    target: Option<&str>,
) -> flex_xfl::TextRun {
    if let Some(url) = url {
        run.raw_attrs.insert("url".to_string(), url.to_string());
    }
    if let Some(target) = target {
        run.raw_attrs
            .insert("target".to_string(), target.to_string());
    }
    run
}

#[test]
fn single_run_anchor_emits_a_tag_inside_font() {
    let lowerer = multi_symbol(
        "AnchorSingle",
        vec![anchored(
            run("_sans", "vars"),
            Some("http://example.com/?a=1&b=2"),
            Some("_blank"),
        )],
    );
    let html = initial_html(&lowerer);
    assert!(
        html.contains(
            "<a href=\"http://example.com/?a=1&amp;b=2\" target=\"_blank\">vars</a></font>"
        ),
        "{html}"
    );
}

#[test]
fn single_run_target_only_anchor() {
    let lowerer = multi_symbol(
        "AnchorTarget",
        vec![anchored(run("_sans", "vars"), None, Some("_self"))],
    );
    let html = initial_html(&lowerer);
    assert!(
        html.contains("<a target=\"_self\">vars</a></font>"),
        "{html}"
    );
}

#[test]
fn multi_run_anchor_wraps_bold_segment() {
    // TLF exporter nesting: FONT > A > B.
    let mut bold = anchored(run("Arial", "CD"), Some("http://example.com"), None);
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    let lowerer = multi_symbol("AnchorBold", vec![run("Arial", "AB"), bold]);
    let html = initial_html(&lowerer);
    assert!(
        html.contains("<a href=\"http://example.com\"><b>CD</b></a></font>"),
        "{html}"
    );
    assert!(html.contains(">AB</font>"), "{html}");
}

#[test]
fn multi_run_anchor_reopens_per_paragraph() {
    // Anchors cannot span paragraphs (TLF links live
    // inside a paragraph): each paragraph segment of an
    // anchored run gets its own <a>.
    let lowerer = multi_symbol(
        "AnchorParas",
        vec![
            run("_sans", "AB"),
            anchored(run("_sans", "A\nB"), Some("http://example.com"), None),
        ],
    );
    let html = initial_html(&lowerer);
    assert_eq!(
        html.matches("<a href=\"http://example.com\">").count(),
        2,
        "{html}"
    );
}

#[test]
fn multi_run_underline_still_gates() {
    // No authored underline form is evidenced (absent
    // from the classic schema and FFDec export drops it).
    let mut underlined = run("Arial", "CD");
    underlined
        .raw_attrs
        .insert("underline".to_string(), "true".to_string());
    let mut element = text_element(true, "", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs = vec![run("Arial", "AB"), underlined];
    let symbol = symbol_with_text("MUnderline", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}
