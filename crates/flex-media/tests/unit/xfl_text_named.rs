//! Named device-face dynamic text pins (see `xfl_text`
//! for the generic-face path): named faces publish as
//! empty device fonts; multi-run rich dynamic text and
//! unevidenced forms (bold/italic named, `*` library
//! markers, library-font faces, empty faces) gate.

use super::xfl::{frame_with, layer_with, timeline_with};
use super::xfl_text::{edit_text, symbol_with_text, text_element};

#[test]
fn named_device_face_dynamic_lowers_empty_device_font() {
    // A named device face publishes exactly like the
    // generic faces: an empty-glyph device DefineFont2
    // carrying the authored name (player substitution),
    // bound to the EditText.
    let named = symbol_with_text(
        "Named",
        text_element(true, "vars", "TimesNewRomanPSMT", 41.0, 21.8),
    );
    let symbols = vec![named];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let font = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("device font tag");
    assert_eq!(font.name.as_bytes(), "TimesNewRomanPSMT".as_bytes());
    assert_eq!(font.version, 3);
    assert!(font.glyphs.is_empty());
    assert!(font.layout.is_none());
    assert_eq!(font.flags, swf::FontFlag::HAS_WIDE_CODES);
    let edit = edit_text(&lowerer);
    assert_eq!(edit.font_id(), Some(font.id));
    let initial_sw = edit.initial_text().expect("initial text");
    let initial = String::from_utf8_lossy(initial_sw.as_bytes()).into_owned();
    assert!(
        initial.contains("face=\"TimesNewRomanPSMT\""),
        "initial HTML names the device face: {initial}"
    );
}

#[test]
fn multi_run_and_unevidenced_dynamic_forms_gate() {
    // Multi-run rich dynamic text still gates (no evidenced
    // field-format rule); so do bold/italic named faces
    // (device-name variant mapping unevidenced), `*`-
    // suffixed library-font references (FFDec import
    // marker), and empty faces. Gates fire before any
    // font allocation: no orphan defs.
    let mut multi = text_element(true, "", "_sans", 10.0, 10.0);
    let extra = multi.text.as_ref().unwrap().runs[0].clone();
    multi.text.as_mut().unwrap().runs.push(extra);
    let mut bold = text_element(true, "x", "Arial", 10.0, 10.0);
    bold.text.as_mut().unwrap().runs[0]
        .raw_attrs
        .insert("bold".to_string(), "true".to_string());
    let mut starred = text_element(true, "x", "MyLibFont*", 10.0, 10.0);
    starred.text.as_mut().unwrap().runs[0].characters = "x".to_string();
    let empty = text_element(true, "x", "", 10.0, 10.0);
    let symbols = vec![
        symbol_with_text("Multi", multi),
        symbol_with_text("BoldNamed", bold),
        symbol_with_text("Starred", starred),
        symbol_with_text("EmptyFace", empty),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(
            lowerer.symbol_sprite(symbol).is_none(),
            "{} gates",
            symbol.name.as_deref().unwrap_or("?")
        );
    }
    assert!(lowerer.defs().is_empty());
}

#[test]
fn library_font_face_dynamic_gates_document() {
    // A face matching a document library font (DOMFontItem)
    // is an embedded-font reference, not a device name: it
    // gates at document lowering. The same face without a
    // library entry lowers as a device font.
    let mk_doc = |with_library: bool| {
        let mut doc = flex_xfl::DomDocument {
            stage: flex_xfl::Stage::default(),
            raw_attrs: std::collections::BTreeMap::new(),
            folders: vec![],
            media: vec![],
            fonts: if with_library {
                vec![flex_xfl::FontItem {
                    name: Some("MyLibFont".to_string()),
                    raw_attrs: std::collections::BTreeMap::new(),
                }]
            } else {
                vec![]
            },
            symbol_includes: vec![],
            timelines: vec![timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(
                    vec![text_element(true, "x", "MyLibFont", 10.0, 10.0)],
                    0,
                    None,
                )],
            )])],
        };
        doc.timelines[0].layers[0].frames[0].elements[0]
            .text
            .as_mut()
            .unwrap()
            .runs[0]
            .characters = "x".to_string();
        doc
    };
    let gated_doc = mk_doc(true);
    let mut gated = flex_media::Lowerer::new(&[]);
    assert!(
        gated.document_tags(&gated_doc).is_none(),
        "library font face gates"
    );
    let device_doc = mk_doc(false);
    let mut device = flex_media::Lowerer::new(&[]);
    assert!(
        device.document_tags(&device_doc).is_some(),
        "same face without library entry is a device font"
    );
}
