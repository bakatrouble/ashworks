//! Library-face static-text drop: an unembeddable
//! document-library-font element drops instead of gating
//! the document (see `xfl_static_text` in flex-media).

use super::xfl::{frame_with, layer_with, timeline_with};
use super::xfl_text::text_element;

#[test]
fn static_unresolvable_library_face_drops_element_not_document() {
    // XFL DOMFontItem carries a font name + embed ranges only,
    // no glyph outlines: when the named system face is absent,
    // the static element drops instead of gating the document
    // (the sample round-trip boundary). The same face without a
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
        let mut lowerer = flex_xfl_compile::Lowerer::new(&[]);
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
        let mut gated = flex_xfl_compile::Lowerer::new(&[]);
        gated.document_tags(&plain).is_none()
    };
    assert!(gates, "non-library unresolved face still gates");
}
