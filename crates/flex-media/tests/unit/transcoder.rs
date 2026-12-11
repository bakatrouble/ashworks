//! Unit tests for `flex_media::transcoder` (public API only).
use flex_media::transcoder::{TranscoderKind, TRANSCODER_ORDER};
#[test]
fn order_is_fonts_images_mp3_svg_fxg_first() {
    assert_eq!(
        &TRANSCODER_ORDER[..6],
        &[
            TranscoderKind::Font,
            TranscoderKind::Jpeg,
            TranscoderKind::LosslessImage,
            TranscoderKind::Mp3Sound,
            TranscoderKind::Svg,
            TranscoderKind::Fxg,
        ]
    );
}

#[test]
fn mime_routing_matches_java_ctors() {
    assert_eq!(
        TranscoderKind::for_mime("image/jpeg"),
        Some(TranscoderKind::Jpeg)
    );
    assert_eq!(
        TranscoderKind::for_mime("image/png"),
        Some(TranscoderKind::LosslessImage)
    );
    assert_eq!(
        TranscoderKind::for_mime("audio/mpeg"),
        Some(TranscoderKind::Mp3Sound)
    );
    assert_eq!(
        TranscoderKind::for_mime("image/svg-xml"),
        Some(TranscoderKind::Svg)
    );
    assert_eq!(
        TranscoderKind::for_mime("text/fxg"),
        Some(TranscoderKind::Fxg)
    );
    assert_eq!(
        TranscoderKind::for_mime("application/x-pbj"),
        Some(TranscoderKind::Pbj)
    );
    assert_eq!(
        TranscoderKind::for_mime("application/x-font-truetype"),
        Some(TranscoderKind::Font)
    );
    assert_eq!(
        TranscoderKind::for_mime("application/x-font"),
        Some(TranscoderKind::Font)
    );
    assert_eq!(TranscoderKind::for_mime("nope/nope"), None);
}
