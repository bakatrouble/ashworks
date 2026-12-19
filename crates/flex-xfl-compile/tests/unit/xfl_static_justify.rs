#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; tag metrics are small"
)]
//! Static justify/indent pins (see `xfl_static_layout`):
//! inter-word distribution with FFDec integerization,
//! paragraph-last left line, first-line indent.

use super::xfl_static_text::{define_text2, sans_font_available};
use super::xfl_text::{symbol_with_text, text_element};

fn font_glyph_advance(lowerer: &flex_xfl_compile::Lowerer<'_>, ch: char) -> i32 {
    let font = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag");
    let glyph = font
        .glyphs
        .iter()
        .find(|g| u32::from(g.code) == u32::from(ch))
        .expect("glyph present");
    (f64::from(glyph.advance) * 240.0 / 1024.0).round() as i32
}

#[test]
fn static_justify_distributes_extra_over_internal_spaces() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // Two-line paragraph: line 1 justifies over its 2
    // internal spaces (FFDec integerization: truncating
    // share, remainder +1 to the earliest spaces), line 2
    // is paragraph-last and stays left. Box = 800 twips.
    let mut element = text_element(false, "A B C\nD E", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs[0].alignment = Some("justify".to_string());
    let symbol = symbol_with_text("StaticJustify", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 2);
    let adv = |c: char| font_glyph_advance(&lowerer, c);
    let line1_width = adv('A') + adv(' ') + adv('B') + adv(' ') + adv('C');
    let extra = 800 - line1_width;
    let (fix, rem) = (extra / 2, extra % 2);
    let first = &text.records[0];
    assert_eq!(first.x_offset, Some(swf::Twips::ZERO));
    assert_eq!(first.glyphs[0].advance, adv('A'));
    assert_eq!(first.glyphs[1].advance, adv(' ') + fix + rem.min(1));
    assert_eq!(first.glyphs[2].advance, adv('B'));
    assert_eq!(first.glyphs[3].advance, adv(' ') + fix);
    assert_eq!(first.glyphs[4].advance, adv('C'));
    let filled: i32 = first.glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(filled, 800, "justified line fills the box");
    // Paragraph-last line: left, natural space advance.
    let last = &text.records[1];
    assert_eq!(last.x_offset, Some(swf::Twips::ZERO));
    assert_eq!(last.glyphs[1].advance, adv(' '));
    assert_eq!(text.bounds.x_max, swf::Twips::new(800));
}

#[test]
fn static_justify_without_spaces_stays_left() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // No eligible internal spaces: no distribution, no gate.
    let mut element = text_element(false, "ABC\nDE", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs[0].alignment = Some("justify".to_string());
    let symbol = symbol_with_text("StaticJustifyNoSpaces", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 2);
    assert_eq!(text.records[0].x_offset, Some(swf::Twips::ZERO));
    let line1: i32 = text.records[0].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(
        line1,
        font_glyph_advance(&lowerer, 'A')
            + font_glyph_advance(&lowerer, 'B')
            + font_glyph_advance(&lowerer, 'C')
    );
}

#[test]
fn static_indent_applies_to_paragraph_first_line_only() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // indent="10" (px -> 200 twips): first line shifted,
    // following lines of the paragraph are not.
    let mut element = text_element(false, "AB\nCD\nEF", "_sans", 60.0, 20.0);
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.raw_attrs.insert("indent".to_string(), "10".to_string());
    let symbol = symbol_with_text("StaticIndent", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 3);
    assert_eq!(text.records[0].x_offset, Some(swf::Twips::new(200)));
    assert_eq!(text.records[1].x_offset, Some(swf::Twips::ZERO));
    assert_eq!(text.records[2].x_offset, Some(swf::Twips::ZERO));
    assert_eq!(text.bounds.x_min, swf::Twips::ZERO);
}

#[test]
fn static_justify_without_box_width_gates() {
    let mut element = text_element(false, "hi there", "_sans", 0.0, 10.0);
    element.text.as_mut().unwrap().runs[0].alignment = Some("justify".to_string());
    let symbol = symbol_with_text("StaticJustifyNoBox", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn static_unicode_separators_gate() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // U+2029/U+2028 are TLF-internal terminators (SpanElement
    // kParagraphTerminator), not evidenced classic XFL
    // <characters> forms (FFDec export writes \r breaks):
    // gate loudly instead of laying them out as glyphs.
    for chars in ["AB\u{2029}CD", "AB\u{2028}CD"] {
        let element = text_element(false, chars, "_sans", 40.0, 20.0);
        let symbol = symbol_with_text("StaticUniSep", element);
        let symbols = vec![symbol];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none(), "{chars:?}");
        assert!(lowerer.defs().is_empty(), "{chars:?}: pre-emission gate");
    }
}

#[test]
fn static_text_align_last_non_start_gates() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // textAlignLast is a TLF-model property with no classic
    // DOMTextAttrs authored form (absent from the pinned
    // XSD; FFDec never writes it): non-start values would
    // change paragraph-last justification unevidenced.
    let mut element = text_element(false, "A B\nC", "_sans", 40.0, 20.0);
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.alignment = Some("justify".to_string());
    run.raw_attrs
        .insert("textAlignLast".to_string(), "justify".to_string());
    let symbol = symbol_with_text("StaticAlignLast", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty(), "gate fires before emission");
}

#[test]
fn static_tlf_text_element_gates() {
    // DOMTLFText parses as preserved Unknown (flex-xfl
    // pin): placement gates loudly, never a guessed layout.
    let mut element = text_element(false, "Hi", "_sans", 40.0, 20.0);
    element.kind = flex_xfl::ElementKind::Unknown("DOMTLFText".to_string());
    element.text = None;
    let symbol = symbol_with_text("StaticTlfGate", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn static_text_align_last_start_matches_default() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // textAlignLast="start" is the landed default (TLF
    // START): accepted, paragraph-last line stays left
    // while line 1 justifies over its internal spaces.
    let mut element = text_element(false, "A B C\nD E", "_sans", 40.0, 20.0);
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.alignment = Some("justify".to_string());
    run.raw_attrs
        .insert("textAlignLast".to_string(), "start".to_string());
    let symbol = symbol_with_text("StaticAlignLastStart", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 2);
    let filled: i32 = text.records[0].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(filled, 800, "line 1 justified to the box");
    assert_eq!(
        text.records[1].glyphs[1].advance,
        font_glyph_advance(&lowerer, ' '),
        "paragraph-last line left-aligned"
    );
}

#[test]
fn static_blank_line_paragraph_indent_and_last() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // Blank-line-delimited paragraphs (landed model):
    // line 1 is paragraph-first (indent) AND paragraph-
    // last (unstretched); line 3 after the blank is
    // paragraph-first again (indent). Box = 800 twips.
    let mut element = text_element(false, "A B C\n\nD E", "_sans", 40.0, 20.0);
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.alignment = Some("justify".to_string());
    run.raw_attrs.insert("indent".to_string(), "10".to_string());
    let symbol = symbol_with_text("StaticParaBlank", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let text = define_text2(&lowerer);
    assert_eq!(text.records.len(), 2, "blank line emits no records");
    let adv = |c: char| font_glyph_advance(&lowerer, c);
    assert_eq!(text.records[0].x_offset, Some(swf::Twips::new(200)));
    let filled0: i32 = text.records[0].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(
        filled0,
        adv('A') + adv(' ') + adv('B') + adv(' ') + adv('C'),
        "paragraph-last line stays natural width"
    );
    assert_eq!(text.records[1].x_offset, Some(swf::Twips::new(200)));
    let filled1: i32 = text.records[1].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(filled1, adv('D') + adv(' ') + adv('E'));
}

fn y_offsets_of(text: &swf::Text) -> Vec<i32> {
    text.records
        .iter()
        .map(|r| r.y_offset.expect("y offset").get())
        .collect()
}

fn tlf_para_lowerer(
    object_attrs: &str,
    flow_attrs: &str,
    name: &str,
) -> flex_xfl_compile::Lowerer<'static> {
    let dir = std::env::temp_dir().join(format!("flex-media-tlf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0"><elements>
   <DOMTLFText left="0" top="0" right="800" bottom="400">
    <tlfFonts><TLFFont platformName="_sans" psName="_sans"/></tlfFonts>
    <markup><tlfTextObject {object_attrs}><TextFlow xmlns="http://ns.adobe.com/textLayout/2008" fontFamily="_sans" fontSize="12" {flow_attrs}><p textAlign="justify" textIndent="10"><span>A B C</span></p><p textAlign="justify" textIndent="10"><span>D E</span></p></TextFlow></tlfTextObject></markup>
   </DOMTLFText>
  </elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc).unwrap();
    let pkg = flex_xfl::XflPackage::open(&dir).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let element = parsed.timelines[0].layers[0].frames[0].elements[0].clone();
    let _ = std::fs::remove_dir_all(&dir);
    let symbol = symbol_with_text(name, element);
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(vec![symbol].into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "{name} lowers"
    );
    lowerer
}

/// Shared geometry assertions: TLF two-paragraph
/// justify+indent text vs the classic single-paragraph
/// two-line baseline (identical y geometry; TLF lines
/// are each paragraph-first and paragraph-last).
fn assert_tlf_para_geometry(tlf_lowerer: &flex_xfl_compile::Lowerer<'_>) {
    let tlf_text = define_text2(tlf_lowerer);
    assert_eq!(
        tlf_text.records.len(),
        2,
        "two TLF paragraph lines, no blank"
    );
    let mut classic = text_element(false, "A B C\nD E", "_sans", 40.0, 20.0);
    let run = &mut classic.text.as_mut().unwrap().runs[0];
    run.alignment = Some("justify".to_string());
    run.raw_attrs.insert("indent".to_string(), "10".to_string());
    let symbol = symbol_with_text("ClassicPara", classic);
    let symbols: &'static [flex_xfl::SymbolItem] = Box::leak(vec![symbol].into_boxed_slice());
    let mut classic_lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(classic_lowerer.symbol_sprite(&symbols[0]).is_some());
    let classic_text = define_text2(&classic_lowerer);
    assert_eq!(y_offsets_of(&tlf_text), y_offsets_of(&classic_text));
    let adv = |c: char| font_glyph_advance(tlf_lowerer, c);
    for record in &tlf_text.records {
        assert_eq!(record.x_offset, Some(swf::Twips::new(200)));
    }
    let filled0: i32 = tlf_text.records[0].glyphs.iter().map(|g| g.advance).sum();
    assert_eq!(
        filled0,
        adv('A') + adv(' ') + adv('B') + adv(' ') + adv('C')
    );
    let classic_filled0: i32 = classic_text.records[0]
        .glyphs
        .iter()
        .map(|g| g.advance)
        .sum();
    assert_eq!(
        classic_filled0, 600,
        "classic line 1 stretched to box minus indent"
    );
    assert_eq!(classic_text.records[1].x_offset, Some(swf::Twips::ZERO));
}

#[test]
fn tlf_static_paragraphs_match_classic_line_geometry() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let lowerer = tlf_para_lowerer(r#"type="Point" editPolicy="readOnly""#, "", "TlfPara");
    assert_tlf_para_geometry(&lowerer);
}

#[test]
fn tlf_paragraph_type_explicit_matches_classic_geometry() {
    if !sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    // Paragraph type lands only with lineBreak="explicit"
    // (TLF default toFit wraps at container width, which
    // landed layout never does); multiline readOnly is
    // static multiline on the same path.
    let lowerer = tlf_para_lowerer(
        r#"type="Paragraph" editPolicy="readOnly" multiline="true""#,
        r#"lineBreak="explicit""#,
        "TlfParaExplicit",
    );
    assert_tlf_para_geometry(&lowerer);
}
