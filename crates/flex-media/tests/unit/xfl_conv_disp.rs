//! Convolution/DisplacementMap gate pins (FLEX-64 follow-up
//! 30): neither kind has an authored XFL encoding in any
//! pinned source (FFDec has no convertFilter branch for
//! either, the JPEXS xfl.xsd defines no such elements,
//! Phoenix handles convolution only via its own
//! `phoenixConvolution` extension attrs), and swf 0.5 has
//! no DisplacementMapFilter record at all. Both parse as
//! `FilterKind::Unknown` (raw attrs preserved in flex-xfl)
//! and gate lowering loudly here.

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
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[0]).is_none(),
            "{name} must gate"
        );
    }
}
