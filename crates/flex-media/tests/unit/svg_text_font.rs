//! Batik's SVG text rule (`SpriteTranscoder.getDefaultFontFamily` =
//! "Arial", `AbstractGraphics2D.drawStringAsShape`): a bare `<text>` with
//! no font-family resolves to vector outlines and emits a DefineShape,
//! never an empty DefineSprite. usvg's default family is "Times New
//! Roman", so the UA default has to be overridden explicitly.

use flex_media::svg::{svg_to_swf_with_fonts, transcode_svg_with_system_fonts};

const BARE_TEXT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text x="1" y="8" font-size="6" fill="black">Hi</text></svg>"#;

#[test]
fn bare_text_uses_arial_ua_default_and_lowers_to_shape() {
    if !std::path::Path::new("/usr/share/fonts").exists() {
        eprintln!("skip: no system fonts on this box");
        return;
    }
    let parsed = transcode_svg_with_system_fonts(BARE_TEXT.as_bytes(), &[]).expect("parse");
    assert!(
        parsed.gates.iter().all(|g| g.element != "text"),
        "bare text must vectorize, not gate: {:?}",
        parsed.gates
    );
    let build = svg_to_swf_with_fonts(BARE_TEXT.as_bytes(), 0, 0, &[], true).expect("emit");
    assert!(
        !build.shapes.is_empty(),
        "text outlines must produce at least one DefineShape"
    );
}
