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
    let mut lowerer = flex_media::Lowerer::new(&symbols);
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
    let mut lowerer = flex_media::Lowerer::new(&[]);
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
