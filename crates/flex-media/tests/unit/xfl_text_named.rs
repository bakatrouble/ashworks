//! Named device-face dynamic text pins (see `xfl_text`
//! for the generic-face path): named faces publish as
//! empty device fonts (bold/italic runs set the tag style
//! flags); faces matching a document library font publish
//! as embedded fonts for the authored subset. Multi-run
//! rich dynamic text, unknown `*` markers, and empty faces
//! still gate.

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

fn styled(element: &mut flex_xfl::TimelineElement, bold: bool, italic: bool) {
    let run = &mut element.text.as_mut().unwrap().runs[0];
    if bold {
        run.raw_attrs.insert("bold".to_string(), "true".to_string());
    }
    if italic {
        run.raw_attrs
            .insert("italic".to_string(), "true".to_string());
    }
}

fn fonts_of<'a>(lowerer: &'a flex_media::Lowerer<'a>) -> Vec<&'a swf::Font<'a>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn bold_italic_named_device_font_carries_style_flags() {
    // Named face + bold/italic runs: the empty device
    // DefineFont2 keeps the authored name and gains the
    // IS_BOLD/IS_ITALIC tag flags (player variant
    // substitution by name+flags); glyphs stay empty.
    let mut element = text_element(true, "x", "Arial", 10.0, 10.0);
    styled(&mut element, true, true);
    let symbol = symbol_with_text("BoldItalic", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let fonts = fonts_of(&lowerer);
    assert_eq!(fonts.len(), 1);
    let font = fonts[0];
    assert_eq!(font.name.as_bytes(), "Arial".as_bytes());
    assert_eq!(font.version, 3);
    assert!(font.glyphs.is_empty());
    assert!(font.layout.is_none());
    assert_eq!(
        font.flags,
        swf::FontFlag::HAS_WIDE_CODES | swf::FontFlag::IS_BOLD | swf::FontFlag::IS_ITALIC
    );
    assert_eq!(edit_text(&lowerer).font_id(), Some(font.id));
}

#[test]
fn styled_named_faces_dedup_apart_from_plain() {
    // Style is part of the device-font identity: plain and
    // bold runs of one face emit two font tags; a second
    // bold run reuses the bold tag.
    let mut bold_a = text_element(true, "x", "Arial", 10.0, 10.0);
    styled(&mut bold_a, true, false);
    let mut bold_b = text_element(true, "x", "Arial", 10.0, 10.0);
    styled(&mut bold_b, true, false);
    let symbols = vec![
        symbol_with_text("Plain", text_element(true, "x", "Arial", 10.0, 10.0)),
        symbol_with_text("BoldA", bold_a),
        symbol_with_text("BoldB", bold_b),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(lowerer.symbol_sprite(symbol).is_some());
    }
    let fonts = fonts_of(&lowerer);
    assert_eq!(fonts.len(), 2);
    let plain = fonts
        .iter()
        .find(|f| !f.flags.contains(swf::FontFlag::IS_BOLD))
        .expect("plain");
    let bold = fonts
        .iter()
        .find(|f| f.flags.contains(swf::FontFlag::IS_BOLD))
        .expect("bold");
    assert_eq!(plain.flags, swf::FontFlag::HAS_WIDE_CODES);
    assert_eq!(
        bold.flags,
        swf::FontFlag::HAS_WIDE_CODES | swf::FontFlag::IS_BOLD
    );
    assert_ne!(plain.id, bold.id);
}

#[test]
fn generic_bold_keeps_landed_empty_font() {
    // Generic faces keep their landed byte shape: bold
    // attrs set no flags and do not split dedup.
    let mut bold = text_element(true, "x", "_sans", 10.0, 10.0);
    styled(&mut bold, true, true);
    let symbols = vec![
        symbol_with_text("GenPlain", text_element(true, "x", "_sans", 10.0, 10.0)),
        symbol_with_text("GenBold", bold),
    ];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(lowerer.symbol_sprite(symbol).is_some());
    }
    let fonts = fonts_of(&lowerer);
    assert_eq!(fonts.len(), 1);
    assert_eq!(fonts[0].flags, swf::FontFlag::HAS_WIDE_CODES);
}

#[test]
fn multi_run_unknown_starred_and_empty_dynamic_gate() {
    // Multi-run rich dynamic text still gates (no evidenced
    // field-format rule); so do `*`-suffixed faces with no
    // matching document library font (FFDec import marker
    // for an unknown library item), and empty faces. Gates
    // fire before any font allocation: no orphan defs.
    let mut multi = text_element(true, "", "_sans", 10.0, 10.0);
    let extra = multi.text.as_ref().unwrap().runs[0].clone();
    multi.text.as_mut().unwrap().runs.push(extra);
    let mut starred = text_element(true, "x", "MyLibFont*", 10.0, 10.0);
    starred.text.as_mut().unwrap().runs[0].characters = "x".to_string();
    let empty = text_element(true, "x", "", 10.0, 10.0);
    let symbols = vec![
        symbol_with_text("Multi", multi),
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
    // is an embedded-font reference, not a device name: with
    // no authored family/subset it gates at document
    // lowering. The same face without a library entry
    // lowers as a device font.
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

fn sans_family() -> Option<String> {
    ["DejaVu Sans", "Liberation Sans", "Arial", "Noto Sans"]
        .iter()
        .find(|f| flex_media::find_system_font(f, false, false).is_some())
        .map(|f| (*f).to_string())
}

fn attrs(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn library_doc(
    face: &str,
    initial: &str,
    font_attrs: std::collections::BTreeMap<String, String>,
) -> flex_xfl::DomDocument {
    flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![flex_xfl::FontItem {
            name: Some("MyLibFont".to_string()),
            raw_attrs: font_attrs,
        }],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(
                vec![text_element(true, initial, face, 40.0, 20.0)],
                0,
                None,
            )],
        )])],
    }
}

#[test]
fn library_font_dynamic_embeds_authored_subset() {
    // Face matching a DOMFontItem publishes an embedded
    // DefineFont2: glyphs for embedRanges index 3 (Numerals)
    // + embeddedCharacters "!" + the always-space, resolved
    // from the item's `font` family, named by the library
    // item name, bound to the EditText.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let doc = library_doc(
        "MyLibFont",
        "5",
        attrs(&[
            ("font", &family),
            ("embedRanges", "3"),
            ("embeddedCharacters", "!"),
        ]),
    );
    let mut lowerer = flex_media::Lowerer::new(&[]);
    let tags = lowerer.document_tags(&doc).expect("library dynamic lowers");
    let font = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag");
    assert_eq!(font.name.as_bytes(), "MyLibFont".as_bytes());
    assert_eq!(font.version, 2);
    let codes: std::collections::BTreeSet<u16> = font.glyphs.iter().map(|g| g.code).collect();
    let mut expected: std::collections::BTreeSet<u16> =
        (u16::from(b'0')..=u16::from(b'9')).collect();
    expected.insert(u16::from(b' '));
    expected.insert(u16::from(b'!'));
    assert_eq!(codes, expected);
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(edit) => Some(edit.as_ref()),
            _ => None,
        })
        .expect("edit text tag");
    assert_eq!(edit.font_id(), Some(font.id));
}

#[test]
fn starred_library_face_resolves_by_stripped_name() {
    // FFDec's `*` import marker: "MyLibFont*" resolves the
    // DOMFontItem named "MyLibFont" and publishes embedded
    // under the stripped name (initial HTML included).
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let doc = library_doc(
        "MyLibFont*",
        "5",
        attrs(&[("font", &family), ("embedRanges", "3")]),
    );
    let mut lowerer = flex_media::Lowerer::new(&[]);
    let tags = lowerer
        .document_tags(&doc)
        .expect("starred library face lowers");
    let font = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag");
    assert_eq!(font.name.as_bytes(), "MyLibFont".as_bytes());
    assert_eq!(font.glyphs.len(), 11, "numerals + always-space");
    let edit = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(edit) => Some(edit.as_ref()),
            _ => None,
        })
        .expect("edit text tag");
    let initial =
        String::from_utf8_lossy(edit.initial_text().expect("initial text").as_bytes()).into_owned();
    assert!(initial.contains("face=\"MyLibFont\""), "{initial}");
    assert!(!initial.contains('*'), "{initial}");
}

#[test]
fn library_font_dynamic_gates_unevidenced_subsets() {
    // Unsupported range indices (point-list tables and the
    // 9999 sentinel), malformed indices, an empty authored
    // subset, and glyphs the resolved family lacks all gate
    // before any tag is emitted.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let cases: Vec<std::collections::BTreeMap<String, String>> = vec![
        attrs(&[("font", &family), ("embedRanges", "7")]),
        attrs(&[("font", &family), ("embedRanges", "9999")]),
        attrs(&[("font", &family), ("embedRanges", "bogus")]),
        attrs(&[("font", &family)]),
        attrs(&[
            ("font", &family),
            ("embedRanges", "3"),
            ("embeddedCharacters", "\u{6f22}"),
        ]),
    ];
    for font_attrs in cases {
        let doc = library_doc("MyLibFont", "5", font_attrs);
        let mut lowerer = flex_media::Lowerer::new(&[]);
        assert!(
            lowerer.document_tags(&doc).is_none(),
            "unevidenced subset gates"
        );
        assert!(lowerer.defs().is_empty(), "no orphan defs on gate");
    }
}
