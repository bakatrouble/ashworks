//! Lesser-style and underline pins (FLEX-64 follow-up
//! 67): multi-run wraps are absolute per the TLF HTML
//! exporter (`exportSpanFormat`: every bold span nests
//! `<B>`, italic `<I>`, underline `<U>`, FONT outermost),
//! matching player span resolution (HTML fields default
//! non-bold/non-underlined; `<b>`/`<i>`/`<u>` scope to
//! their contents). Static text has no underline glyph
//! form and gates loudly.

use super::xfl_text::{symbol_with_text, text_element};
use super::xfl_text_multi::{initial_html, multi_symbol, run};

#[test]
fn multi_run_unitalic_variance_encodes_absolute_i_tag() {
    let mut italic = run("Arial", "AB");
    italic
        .raw_attrs
        .insert("italic".to_string(), "true".to_string());
    let lowerer = multi_symbol("MUnitalic", vec![italic, run("Arial", "CD")]);
    let html = initial_html(&lowerer);
    assert!(html.contains("<i>AB</i></font>"), "{html}");
    assert!(html.contains(">CD</font>"), "{html}");
}

#[test]
fn multi_run_bold_underline_nests_u_inside_b() {
    // TLF exporter order: FONT > B > I > U > text.
    let mut both = run("Arial", "CD");
    both.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    both.raw_attrs
        .insert("underline".to_string(), "true".to_string());
    let lowerer = multi_symbol("MBoldUnderline", vec![run("Arial", "AB"), both]);
    let html = initial_html(&lowerer);
    assert!(html.contains("<b><u>CD</u></b></font>"), "{html}");
}

#[test]
fn single_run_underline_encodes_u_tag() {
    let mut underlined = run("Arial", "AB");
    underlined
        .raw_attrs
        .insert("underline".to_string(), "true".to_string());
    let lowerer = multi_symbol("SUnderline", vec![underlined]);
    let html = initial_html(&lowerer);
    assert!(html.contains("<u>AB</u></font>"), "{html}");
}

#[test]
fn static_underline_run_gates() {
    // No static glyph underline form exists: loud gate,
    // never a silent drop.
    let mut element = text_element(false, "AB", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs[0]
        .raw_attrs
        .insert("underline".to_string(), "true".to_string());
    let symbol = symbol_with_text("StaticUnderline", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn multi_run_library_unbold_emits_both_variants() {
    // Library face bold then plain: both embedded
    // variants emit (span lookup is name+style); the
    // plain segment carries no <b>.
    use super::xfl_text_named::{attrs, library_doc, sans_family};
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
    let mut bold = run("MyLibFont", "5");
    bold.raw_attrs
        .insert("bold".to_string(), "true".to_string());
    doc.timelines[0].layers[0].frames[0].elements[0]
        .text
        .as_mut()
        .unwrap()
        .runs = vec![bold, run("MyLibFont", "7")];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&[]);
    let tags = lowerer
        .document_tags(&doc)
        .expect("library unbold variance lowers");
    let fonts: Vec<&swf::Font<'_>> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(fonts.len(), 2, "bold + plain embedded variants");
    assert!(
        fonts
            .iter()
            .any(|f| f.flags.contains(swf::FontFlag::IS_BOLD))
    );
    assert!(
        fonts
            .iter()
            .any(|f| !f.flags.contains(swf::FontFlag::IS_BOLD))
    );
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(e) => Some(e.as_ref()),
            _ => None,
        })
        .expect("edit text");
    let html = String::from_utf8_lossy(edit.initial_text().unwrap().as_bytes()).into_owned();
    assert!(html.contains("<b>5</b></font>"), "{html}");
    assert!(html.contains(">7</font>"), "{html}");
}

fn tlf_parsed_element(
    name: &str,
    node_attrs: &str,
    object_attrs: &str,
    flow_inner: &str,
) -> flex_xfl::TimelineElement {
    let dir = std::env::temp_dir().join(format!("flex-media-tlf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0"><elements>
   <DOMTLFText left="0" top="0" right="800" bottom="400" {node_attrs}>
    <tlfFonts><TLFFont platformName="_sans" psName="_sans"/></tlfFonts>
    <markup><tlfTextObject {object_attrs}><TextFlow xmlns="http://ns.adobe.com/textLayout/2008" fontFamily="_sans" fontSize="12"><p>{flow_inner}</p></TextFlow></tlfTextObject></markup>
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
    element
}

fn edit_flags(edit: &swf::EditText<'_>) -> (bool, bool, bool, bool, Vec<u8>, Option<u16>) {
    (
        edit.is_multiline(),
        edit.is_word_wrap(),
        edit.is_read_only(),
        edit.is_selectable(),
        edit.variable_name().as_bytes().to_vec(),
        edit.max_length(),
    )
}

#[test]
fn classic_dynamic_variable_name_and_max_length_carry() {
    // FFDec classic export writes variableName/maxCharacters
    // from the SWF tag; the publish inverse carries them.
    let mut element = text_element(true, "Hi", "_sans", 40.0, 20.0);
    element
        .text
        .as_mut()
        .unwrap()
        .raw_attrs
        .insert("variableName".to_string(), "myVar".to_string());
    element
        .text
        .as_mut()
        .unwrap()
        .raw_attrs
        .insert("maxCharacters".to_string(), "7".to_string());
    let symbol = symbol_with_text("DynVar", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let edit = super::xfl_text::edit_text(&lowerer);
    assert_eq!(edit.variable_name().as_bytes(), b"myVar");
    assert_eq!(edit.max_length(), Some(7));

    // Malformed maxCharacters gates loudly.
    let mut element = text_element(true, "Hi", "_sans", 40.0, 20.0);
    element
        .text
        .as_mut()
        .unwrap()
        .raw_attrs
        .insert("maxCharacters".to_string(), "abc".to_string());
    let symbol = symbol_with_text("DynVarBad", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn tlf_readselect_flags_match_classic_dynamic() {
    // TLF readSelect+multiline+variableName+maxChars
    // lowers to the identical flag tuple as the classic
    // dynamic equivalent (DOMDynamicText lineType/
    // variableName/maxCharacters) — TLF knob mapping
    // is identity. (readWrite gated per follow-up 69:
    // no editable-input classic equivalent landed.)
    let tlf_element = tlf_parsed_element(
        "dyn-rw",
        r#"variableName="myVar""#,
        r#"type="Point" editPolicy="readSelect" multiline="true" maxChars="7""#,
        "<span>Hi</span>",
    );
    assert!(
        tlf_element.text.as_ref().unwrap().dynamic,
        "readSelect is dynamic"
    );
    let symbol = symbol_with_text("TlfRs", tlf_element);
    let symbols = vec![symbol];
    let mut tlf_lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        tlf_lowerer.symbol_sprite(&symbols[0]).is_some(),
        "TLF readWrite lowers"
    );
    let tlf_flags = edit_flags(&super::xfl_text::edit_text(&tlf_lowerer));

    let mut classic = text_element(true, "Hi", "_sans", 40.0, 20.0);
    let raw = &mut classic.text.as_mut().unwrap().raw_attrs;
    raw.remove("isSelectable");
    raw.insert("variableName".to_string(), "myVar".to_string());
    raw.insert("maxCharacters".to_string(), "7".to_string());
    let symbol = symbol_with_text("ClassicDyn", classic);
    let symbols = vec![symbol];
    let mut classic_lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(classic_lowerer.symbol_sprite(&symbols[0]).is_some());
    let classic_flags = edit_flags(&super::xfl_text::edit_text(&classic_lowerer));
    assert_eq!(tlf_flags, classic_flags);
    assert_eq!(
        tlf_flags,
        (true, true, true, true, b"myVar".to_vec(), Some(7))
    );
}

#[test]
fn classic_input_text_emits_editable_field() {
    // DOMInputText form (TextData.input): identical to
    // the display-dynamic tuple except readOnly=false
    // (FFDec exports editable SWF fields as DOMInputText).
    let mut input_el = text_element(true, "Hi", "_sans", 40.0, 20.0);
    let raw = &mut input_el.text.as_mut().unwrap().raw_attrs;
    raw.remove("isSelectable");
    raw.insert("variableName".to_string(), "myVar".to_string());
    raw.insert("maxCharacters".to_string(), "7".to_string());
    input_el.text.as_mut().unwrap().input = true;
    let symbol = symbol_with_text("ClassicInput", input_el);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some(), "input lowers");
    let flags = edit_flags(&super::xfl_text::edit_text(&lowerer));
    assert_eq!(flags, (true, true, false, true, b"myVar".to_vec(), Some(7)));
}

#[test]
fn tlf_readwrite_flags_match_classic_input() {
    // TLF readWrite lowers to the classic input tuple
    // (readOnly=false), distinct from readSelect/display.
    let tlf_element = tlf_parsed_element(
        "dyn-rw",
        r#"variableName="myVar""#,
        r#"type="Point" editPolicy="readWrite" multiline="true" maxChars="7""#,
        "<span>Hi</span>",
    );
    let text = tlf_element.text.as_ref().unwrap();
    assert!(text.dynamic && text.input, "readWrite is dynamic input");
    let symbol = symbol_with_text("TlfRw", tlf_element);
    let symbols = vec![symbol];
    let mut tlf_lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        tlf_lowerer.symbol_sprite(&symbols[0]).is_some(),
        "TLF readWrite lowers"
    );
    let tlf_flags = edit_flags(&super::xfl_text::edit_text(&tlf_lowerer));
    assert_eq!(
        tlf_flags,
        (true, true, false, true, b"myVar".to_vec(), Some(7))
    );

    let mut classic = text_element(true, "Hi", "_sans", 40.0, 20.0);
    let raw = &mut classic.text.as_mut().unwrap().raw_attrs;
    raw.remove("isSelectable");
    raw.insert("variableName".to_string(), "myVar".to_string());
    raw.insert("maxCharacters".to_string(), "7".to_string());
    classic.text.as_mut().unwrap().input = true;
    let symbol = symbol_with_text("ClassicInput2", classic);
    let symbols = vec![symbol];
    let mut classic_lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(classic_lowerer.symbol_sprite(&symbols[0]).is_some());
    assert_eq!(
        tlf_flags,
        edit_flags(&super::xfl_text::edit_text(&classic_lowerer))
    );
}

#[test]
fn static_url_run_gates() {
    // Static glyphs carry no anchor concept: a static
    // run with url/target raw attrs gates loudly
    // (classic precedent probe: pre-fix this lowered
    // and silently dropped the link).
    let mut element = text_element(false, "AB", "_sans", 40.0, 20.0);
    element.text.as_mut().unwrap().runs[0]
        .raw_attrs
        .insert("url".to_string(), "http://x".to_string());
    let symbol = symbol_with_text("StaticUrl", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn tlf_dynamic_link_encodes_anchor_tag() {
    // TLF readSelect link lowers to the classic dynamic
    // anchor encoding inside the segment <font>.
    let element = tlf_parsed_element(
        "dyn-link",
        "",
        r#"type="Point" editPolicy="readSelect""#,
        r#"<span>Hi </span><a href="http://x" target="_blank"><span>Yo</span></a>"#,
    );
    assert!(element.text.as_ref().unwrap().dynamic);
    let symbol = symbol_with_text("TlfLinkDyn", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "TLF dynamic link lowers"
    );
    let html = initial_html(&lowerer);
    assert!(
        html.contains("<a href=\"http://x\" target=\"_blank\">Yo</a></font>"),
        "{html}"
    );
}

#[test]
fn tlf_static_link_gates() {
    // Static TLF link: conversion carries url/target,
    // static lowering gates loudly (no anchor form).
    let element = tlf_parsed_element(
        "static-link",
        "",
        r#"type="Point" editPolicy="readOnly""#,
        r#"<a href="http://x"><span>Yo</span></a>"#,
    );
    assert!(!element.text.as_ref().unwrap().dynamic);
    let symbol = symbol_with_text("TlfLinkStatic", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn static_tab_char_gates() {
    // Landed-layout probe (follow-up 76): a literal tab
    // char in classic static text gates at glyph
    // coverage (no tab glyph path exists); recorded as
    // the durable pin for the tab inventory-close.
    if !super::xfl_static_text::sans_font_available() {
        eprintln!("skip: no sans system font on this box");
        return;
    }
    let element = text_element(false, "A\tB", "_sans", 80.0, 20.0);
    let symbol = symbol_with_text("StaticTab", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}
