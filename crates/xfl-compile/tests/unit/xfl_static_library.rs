//! Library-face static-text gate: an unembeddable
//! document-library-font element (no project font file, no
//! system face) gates the document with a diagnostic
//! instead of silently dropping (see `xfl_static_text`).

use super::xfl::{frame_with, layer_with, timeline_with};
use super::xfl_text::text_element;

#[test]
fn static_unresolvable_library_face_gates_document() {
    // A DOMFontItem without a project font file whose family
    // is absent from the system gates the document (no silent
    // drop, no substitution). The same face without a library
    // font item still gates. Item name differs from the
    // family runs carry (FFDec: `Fonts/Font 39` /
    // `Raleway Thin`), so matching must cover the family.
    let face = "No Such Library Face XYZ";
    let document = |with_font: bool| ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: if with_font {
            vec![ash_xfl::FontItem {
                name: Some("Fonts/Font 1".to_string()),
                raw_attrs: [("font".to_string(), face.to_string())].into(),
            }]
        } else {
            vec![]
        },
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![text_element(false, "hi", face, 10.0, 10.0)],
                0,
                None,
            )],
        )])],
    };
    let gated = {
        let doc = document(true);
        let mut lowerer = ash_xfl_compile::Lowerer::new(&[]);
        let none = lowerer.document_tags(&doc).is_none();
        let reason = lowerer.font_gate_reason().map(str::to_string);
        assert!(
            reason.as_deref().is_some_and(|r| r.contains(face)),
            "gate diagnostic names the face: {reason:?}"
        );
        none
    };
    assert!(gated, "unresolved library face gates the document");
    let plain_gates = {
        let plain = document(false);
        let mut gated = ash_xfl_compile::Lowerer::new(&[]);
        gated.document_tags(&plain).is_none()
    };
    assert!(plain_gates, "non-library unresolved face still gates");
}
