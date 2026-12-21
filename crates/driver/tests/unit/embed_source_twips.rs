//! Synthetic check of `MovieTranscoder.generateTopLevelLoaderSource`
//! (MovieTranscoder.java:292-330): the stage rectangle is emitted in
//! twips with the `/20` conversion left in the generated ActionScript.

use ash_as3::adapters::top_level_swf_loader_source;

#[test]
fn top_level_loader_keeps_twips_division_in_source() {
    let code = top_level_swf_loader_source("", "Main_S2", 2000, 1500, "s.swf");
    // Canonical AST-printer spacing; the division stays in the
    // generated source (not precomputed in Rust).
    assert!(code.contains("initialWidth = 2000 / 20;"), "{code}");
    assert!(code.contains("initialHeight = 1500 / 20;"), "{code}");
    assert!(!code.contains("initialWidth = 100;"), "{code}");
    assert!(!code.contains("initialHeight = 75;"), "{code}");
    assert!(ash_asc_parser::parser::parse(&code).is_ok(), "{code}");
}
