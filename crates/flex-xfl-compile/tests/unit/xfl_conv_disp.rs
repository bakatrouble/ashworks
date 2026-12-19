//! Convolution/DisplacementMap gate pins (FLEX-64 follow-ups
//! 30 + 51): neither kind has an authored XFL encoding in
//! any pinned source — FFDec `convertFilter` branches are
//! exactly DropShadow/Blur/Glow/Bevel/GradientGlow/
//! GradientBevel/ColorMatrix (convolution records are
//! dropped on export), the JPEXS xfl.xsd defines no such
//! elements, and Phoenix handles convolution only via its
//! own `phoenixConvolution` extension attrs. swf 0.5 DOES
//! model `ConvolutionFilter` (rows/cols/matrix/divisor/
//! bias/default_color/CLAMP|PRESERVE_ALPHA) but with no
//! evidenced authored spelling to map from, and has no
//! `DisplacementMapFilter` variant at all (Filter ids 0-7),
//! so displacement cannot encode regardless. Both parse as
//! `FilterKind::Unknown` (raw attrs preserved in flex-xfl)
//! and gate lowering loudly here, with or without
//! plausible-looking authored attrs.

use super::xfl_text::{symbol_with_text, text_element};

fn unknown_entry(name: &str) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::Unknown(name.to_string()),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

#[test]
fn convolution_and_displacement_map_gate() {
    for name in ["ConvolutionFilter", "DisplacementMapFilter"] {
        let mut element = text_element(true, "", "_sans", 45.8, 15.9);
        element.filters = vec![unknown_entry(name)];
        let symbols = vec![symbol_with_text("Gate", element)];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[0]).is_none(),
            "{name} must gate"
        );
    }
}

fn entry_with_attrs(name: &str, attrs: &[(&str, &str)]) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::Unknown(name.to_string()),
        raw_attrs: attrs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect(),
    }
}

#[test]
fn convolution_and_displacement_with_plausible_attrs_still_gate() {
    // Full SWF-field-shaped authored spellings must not be
    // guessed into lowering for either kind.
    let cases = [
        entry_with_attrs(
            "ConvolutionFilter",
            &[
                ("matrixX", "3"),
                ("matrixY", "3"),
                ("matrix", "0 -1 0 -1 5 -1 0 -1 0"),
                ("divideBy", "1"),
                ("bias", "0"),
                ("preserveAlpha", "true"),
                ("clamp", "true"),
            ],
        ),
        entry_with_attrs(
            "DisplacementMapFilter",
            &[
                ("scale", "20"),
                ("componentX", "R"),
                ("componentY", "G"),
                ("mode", "wrap"),
            ],
        ),
    ];
    for entry in cases {
        let name = match &entry.kind {
            flex_xfl::FilterKind::Unknown(name) => name.clone(),
            _ => unreachable!(),
        };
        let mut element = text_element(true, "", "_sans", 45.8, 15.9);
        element.filters = vec![entry];
        let symbols = vec![symbol_with_text("Gate", element)];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none(), "{name} gates");
        assert!(lowerer.defs().is_empty(), "{name}: no partial emission");
    }
}

#[test]
fn convolution_beside_landed_filter_gates_whole_element() {
    // Authored order is preserved for landed kinds, but an
    // Unknown sibling gates the whole element pre-emission
    // (no partial filter list is ever emitted).
    let landed = flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::Blur(flex_xfl::BlurData {
            blur_x: Some(2.0),
            blur_y: Some(2.0),
            quality: Some(1.0),
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let mut element = text_element(true, "", "_sans", 45.8, 15.9);
    element.filters = vec![landed, unknown_entry("ConvolutionFilter")];
    let symbols = vec![symbol_with_text("Gate", element)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}
