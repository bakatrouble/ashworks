//! `webtier-api-probe` adaptation (transcoder factory arm):
//! `WebTierAPI.getTranscoders` (`WebTierAPI.java:241-250`) returns
//! JPEG, LosslessImage, SVG, Sound, Movie, Font, Data, XML, Skin and
//! PBJ transcoders. Each Java transcoder registers its MIME types in
//! its constructor (`MimeMappings.java:35-51` constants):
//!
//! * `JPEGTranscoder.java:41` — JPG + JPEG
//! * `LosslessImageTranscoder.java:58` — GIF + PNG
//! * `SVGTranscoder.java:50` — SVG + SVG_XML
//! * `SoundTranscoder.java:93` — MP3
//! * `MovieTranscoder.java:52` — FLASH
//! * `FontTranscoder.java:67` — TTF + OTF + FONT + TTC + DFONT
//! * `DataTranscoder.java:40` — `application/octet-stream`
//! * `XMLTranscoder.java:45` — XML
//! * `SkinTranscoder.java:54` — SKIN (`skin`)
//! * `PBJTranscoder.java:41` — PBJ
//!
//! `transcoder.rs` already pins jpeg/png/mp3/svg-xml/pbj/font-ttf
//! routing; this file completes the remaining registrations through
//! `TranscoderKind::for_mime`/`mime_types`.

use flex_media::transcoder::{TRANSCODER_ORDER, TranscoderKind};

#[test]
fn webtier_transcoder_mime_registrations_route() {
    let cases = [
        ("image/jpg", TranscoderKind::Jpeg),
        ("image/gif", TranscoderKind::LosslessImage),
        ("image/svg", TranscoderKind::Svg),
        ("application/x-shockwave-flash", TranscoderKind::Movie),
        ("application/x-font-opentype", TranscoderKind::Font),
        (
            "application/x-font-truetype-collection",
            TranscoderKind::Font,
        ),
        ("application/x-dfont", TranscoderKind::Font),
        ("text/xml", TranscoderKind::Data),
        ("application/octet-stream", TranscoderKind::Data),
        ("skin", TranscoderKind::Skin),
    ];
    for (mime, expected) in cases {
        assert_eq!(
            TranscoderKind::for_mime(mime),
            Some(expected),
            "mime {mime}"
        );
    }
}

#[test]
fn font_transcoder_registers_the_java_five() {
    // `FontTranscoder.java:67` registers TTF, OTF, FONT, TTC and
    // DFONT (`MimeMappings.java:44-48`). The port additionally
    // accepts the historical `application/x-font-ttc` spelling —
    // recorded in the util-slice gap ledger, not asserted here.
    let font_mimes = TranscoderKind::Font.mime_types();
    for mime in [
        "application/x-font-truetype",
        "application/x-font-opentype",
        "application/x-font",
        "application/x-font-truetype-collection",
        "application/x-dfont",
    ] {
        assert!(font_mimes.contains(&mime), "font mimes missing {mime}");
    }
}

#[test]
fn every_webtier_transcoder_kind_is_registered() {
    // All ten `getTranscoders` kinds exist in the Rust registry
    // (the port folds Data+XML into one `Data` kind and adds an
    // `Fxg` extension kind — see the registry module doc).
    for kind in [
        TranscoderKind::Jpeg,
        TranscoderKind::LosslessImage,
        TranscoderKind::Svg,
        TranscoderKind::Mp3Sound,
        TranscoderKind::Movie,
        TranscoderKind::Font,
        TranscoderKind::Data,
        TranscoderKind::Skin,
        TranscoderKind::Pbj,
    ] {
        assert!(
            TRANSCODER_ORDER.contains(&kind),
            "missing transcoder kind {kind:?}"
        );
        assert!(!kind.mime_types().is_empty(), "{kind:?} registers no mimes");
    }
}
