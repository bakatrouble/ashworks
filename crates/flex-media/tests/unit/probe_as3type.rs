//! Java probe adaptations (as3type slice): `SoundTranscoder` /
//! `AbstractTranscoder` registration and attribute surface
//! (`SoundTranscoder.java:91-99`, `AbstractTranscoder.java:84-94,
//! 206-252`), `EmbedUtil` routing arms (`EmbedUtil.java:202-240,264-294`)
//! and the `CachedFontManager.createDefineFont` tag-version choice
//! (`CachedFontManager.java:96-99`). Custom transcoder registration,
//! `getAssociatedClass` for non-sound tags, `generateSource`/`clear`
//! and the sync-scan `readFully` have no Rust equivalent (gap ledger
//! in `docs/workflow/probe-adaptation.md`).

use std::collections::HashMap;

use flex_media::{
    EmbedContext, EmbedRequest, EmbedTranscodeError, FontOptions, TranscoderKind, extract_ttf,
    route_embed, transcode_embed, transcode_font,
};

fn sdk_roboto() -> Vec<u8> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apache-flex-sdk-4.16.1-src/frameworks/projects/mobiletheme",
        "/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf"
    );
    std::fs::read(p).expect("SDK Roboto-Regular.ttf fixture")
}

/// Three synthetic MPEG1 Layer-III frames (128 kbps, 44.1 kHz):
/// header `FF FB 90 00`, frame length 417 bytes (as in `mp3.rs`).
fn three_frames() -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    let mut bytes = Vec::new();
    for _ in 0..3 {
        bytes.extend_from_slice(&frame);
    }
    bytes
}

#[test]
fn sound_transcoder_registration_surface() {
    // `isSupported` is case-insensitive equals over the ctor list
    // (`AbstractTranscoder.java:84-94`); `SoundTranscoder` registers
    // only `audio/mpeg` (`SoundTranscoder.java:91-94`) and supports
    // no attributes at all (`:96-99`, probe arm: `"source"` → false
    // as a *supported attribute*). `getAssociatedClass` maps a
    // `DefineSound` tag to `<core>.SoundAsset` (`:224-225`).
    assert_eq!(
        TranscoderKind::for_mime("AUDIO/MPEG"),
        Some(TranscoderKind::Mp3Sound)
    );
    assert_eq!(TranscoderKind::Mp3Sound.mime_types(), &["audio/mpeg"]);
    assert!(
        TranscoderKind::Mp3Sound
            .supported_attributes("audio/mpeg")
            .is_empty()
    );
    assert_eq!(
        TranscoderKind::Mp3Sound.java_class_name("audio/mpeg"),
        "flex2.compiler.media.SoundTranscoder"
    );
    assert_eq!(
        TranscoderKind::Mp3Sound.associated_class(),
        "mx.core.SoundAsset"
    );
}

#[test]
fn route_embed_null_and_explicit_mime_arms() {
    // Empty args (no mimeType, no source, no skinClass): Java's
    // worker logs `NoMatchingTranscoder(null)` and returns null
    // (`EmbedUtil.java:224-229`).
    let err = route_embed(None, None, None, None, None, "pkg.X").unwrap_err();
    assert_eq!(
        err,
        EmbedTranscodeError::NoMatchingTranscoder { mime: None }
    );
    assert_eq!(
        err.to_string(),
        "no transcoder registered for mimeType 'null'"
    );
    // An explicit `mimeType` arg wins over extension inference
    // (`:202-222`): inference runs only when the arg is absent, so an
    // unknown source extension does not fail here.
    let routed = route_embed(
        Some("image/png"),
        Some("missing.zzz"),
        None,
        None,
        None,
        "pkg.Img",
    )
    .expect("explicit png routes");
    assert_eq!(routed.kind, TranscoderKind::LosslessImage);
    assert_eq!(routed.mime_type, "image/png");
    assert_eq!(routed.export_symbol.as_deref(), Some("pkg.Img"));
}

#[test]
fn sound_attribute_gate_rejects_bogus_but_skips_source() {
    // `AbstractTranscoder.transcode` attribute gate
    // (`AbstractTranscoder.java:101-112`): reserved keys pass,
    // anything else must be supported — sound supports none, so
    // `bogus` is rejected naming the Java class, while a plain
    // `source` embed transcodes.
    let files: HashMap<String, Vec<u8>> = HashMap::from([("a.mp3".to_string(), three_frames())]);
    let resolve = |path: &str| files.get(path).cloned();
    let find = |_: &str| false;
    let ctx = EmbedContext {
        resolve: &resolve,
        find_skin_source: &find,
        fxg_resolver: None,
    };
    let bogus = EmbedRequest::from_attributes(
        "pkg.Snd",
        vec![
            ("source".into(), "a.mp3".into()),
            ("bogus".into(), "1".into()),
        ],
    );
    let err = transcode_embed(&bogus, &ctx).unwrap_err();
    assert_eq!(
        err.to_string(),
        "transcoding parameter 'bogus' is not supported by 'flex2.compiler.media.SoundTranscoder'"
    );
    let plain = EmbedRequest::from_attributes("pkg.Snd", vec![("source".into(), "a.mp3".into())]);
    let outcome = transcode_embed(&plain, &ctx).expect("plain mp3 embed");
    assert_eq!(outcome.kind, TranscoderKind::Mp3Sound);
    assert!(matches!(
        outcome.asset,
        flex_media::TranscodedAsset::Sound { .. }
    ));
}

#[test]
fn font_tag_version_follows_define_font3_flag_and_bad_bytes_fail() {
    // `createDefineFont` picks twips iff `tagCode ==
    // stagDefineFont3` (`CachedFontManager.java:96-99`); the probe's
    // tagCode 0 takes the DefineFont2 arm. Unparseable bytes fail
    // the load instead of yielding an empty tag (Java:
    // `createFontFromLocation` null → `throwFontNotFound`,
    // `:100-119`).
    let bytes = sdk_roboto();
    let plain = transcode_font(
        &bytes,
        &FontOptions {
            define_font3: false,
            ..FontOptions::default()
        },
        &['A'],
    )
    .expect("font2 transcode");
    assert_eq!(plain.version, 2);
    let twips = transcode_font(
        &bytes,
        &FontOptions {
            define_font3: true,
            ..FontOptions::default()
        },
        &['A'],
    )
    .expect("font3 transcode");
    assert_eq!(twips.version, 3);
    assert!(extract_ttf(&[], &['A']).is_err());
    assert!(transcode_font(&[], &FontOptions::default(), &['A']).is_err());
}
