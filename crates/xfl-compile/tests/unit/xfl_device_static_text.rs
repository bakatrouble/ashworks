//! Static text rendered with device fonts (`fontRenderingMode`
//! `device`) publishes as a read-only unselectable
//! `DefineEditText` over an empty device font: no outline
//! `DefineText`, and no embedding of a same-family library
//! font (which may carry only a glyph subset).

use super::xfl::{frame_with, layer_with, timeline_with};
use super::xfl_text::text_element;

fn document(mode: Option<&str>) -> ash_xfl::DomDocument {
    let mut element = text_element(false, "Language Learning", "Arial", 140.0, 12.0);
    if let Some(mode) = mode {
        element
            .text
            .as_mut()
            .expect("text")
            .raw_attrs
            .insert("fontRenderingMode".to_string(), mode.to_string());
    }
    ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![ash_xfl::FontItem {
            name: Some("Fonts/Font 1".to_string()),
            raw_attrs: [("font".to_string(), "Arial".to_string())].into(),
        }],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![element], 0, None)],
        )])],
    }
}

#[test]
fn device_static_text_becomes_readonly_edit_text_over_device_font() {
    let doc = document(Some("device"));
    let tags = ash_xfl_compile::Lowerer::new(&[])
        .document_tags(&doc)
        .expect("device static text lowers without outlines");
    let edit = tags
        .iter()
        .find_map(|tag| match tag {
            swf::Tag::DefineEditText(edit) => Some(edit),
            _ => None,
        })
        .expect("a DefineEditText");
    assert!(edit.is_read_only());
    assert!(!edit.is_selectable());
    assert!(!edit.use_outlines());
    assert!(
        !tags
            .iter()
            .any(|tag| matches!(tag, swf::Tag::DefineText(_))),
        "no outline text tag"
    );
    let font = tags
        .iter()
        .find_map(|tag| match tag {
            swf::Tag::DefineFont2(font) => Some(font),
            _ => None,
        })
        .expect("an empty device font");
    assert!(font.glyphs.is_empty());
}
