//! Publish-settings lowering tests:
//! the active profile's JPEG `Quality` becomes the default for
//! bitmaps without a per-item quality; authored settings whose
//! byte effect has no owner here (`OverrideSounds`, SWF
//! format disabled, invalid Quality) gate the document
//! loudly. Header-owned settings (compression/version) are
//! parsed/preserved upstream and do not gate here (documented
//! in `xfl_bitmap`); `OmitTraceActions` is owned by timeline
//! ABC generation downstream (see `omit_trace` dispositions).

use super::xfl::{frame_with, instance_element, layer_with, timeline_with};
use ash_xfl::{Matrix2d, MediaItem, MediaKind};
use std::collections::BTreeMap;

// 2x2 RGBA PNG (same payload as the `xfl_bitmap` suite).
const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];

fn flash_props(quality: Option<u8>) -> ash_xfl::PublishFlashProps {
    ash_xfl::PublishFlashProps {
        quality,
        ..Default::default()
    }
}

fn settings_with(flash: ash_xfl::PublishFlashProps) -> ash_xfl::PublishSettings {
    ash_xfl::PublishSettings {
        profiles: vec![ash_xfl::PublishProfile {
            name: Some("Default".to_string()),
            current: true,
            format: None,
            flash: Some(flash),
            html: None,
            raw_attrs: BTreeMap::new(),
        }],
    }
}

fn document_with_bitmap() -> ash_xfl::DomDocument {
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = ash_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = None;
    el.bitmap_item_ref = Some("img.png".to_string());
    el.name = None;
    el.color = None;
    ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: BTreeMap::new(),
        folders: vec![],
        media: vec![MediaItem {
            kind: MediaKind::Bitmap,
            name: Some("img.png".to_string()),
            href: Some("img.png".to_string()),
            compression_type: Some("jpeg".to_string()),
            quality: None,
            raw_attrs: BTreeMap::new(),
        }],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )])],
    }
}

fn lower_with(settings: Option<ash_xfl::PublishSettings>) -> Option<Vec<u8>> {
    let document = document_with_bitmap();
    let resolver: ash_xfl_compile::FileResolver<'static> =
        Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
    let mut lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&[], Some(resolver));
    if let Some(settings) = settings {
        lowerer = lowerer.with_publish_settings(settings);
    }
    let tags = lowerer.document_tags(&document)?;
    tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsJpeg3(bits) => Some(bits.data.to_vec()),
        _ => None,
    })
}

#[test]
fn publish_quality_is_the_default_jpeg_quality() {
    let expected65 = ash_media::transcode_jpeg3(PNG_2X2, 65).unwrap().jpeg_data;
    let expected_default = ash_media::transcode_jpeg3(PNG_2X2, 80).unwrap().jpeg_data;
    assert_ne!(
        expected65, expected_default,
        "fixture distinguishes qualities"
    );
    let with_publish = lower_with(Some(settings_with(flash_props(Some(65)))));
    assert_eq!(with_publish.as_deref(), Some(expected65.as_slice()));
    let without = lower_with(None);
    assert_eq!(without.as_deref(), Some(expected_default.as_slice()));
}

#[test]
fn unownable_publish_settings_gate_the_document() {
    let override_sounds = {
        let mut flash = flash_props(Some(80));
        flash.override_sounds = true;
        settings_with(flash)
    };
    let invalid_quality = {
        let mut flash = flash_props(None);
        flash
            .raw
            .insert("Quality".to_string(), "banana".to_string());
        settings_with(flash)
    };
    let mut swf_disabled = settings_with(flash_props(Some(80)));
    swf_disabled.profiles[0].format = Some(ash_xfl::PublishFormatProps {
        flash_enabled: Some(false),
        raw: BTreeMap::new(),
    });
    for settings in [override_sounds, invalid_quality, swf_disabled] {
        assert!(lower_with(Some(settings)).is_none());
    }
    // Header-owned settings parse/preserve upstream and do not
    // gate tag lowering here.
    let header_owned = {
        let mut flash = flash_props(Some(80));
        flash.compress_movie = Some(true);
        flash.compression_type = Some(true);
        flash.version = Some(8);
        settings_with(flash)
    };
    assert!(lower_with(Some(header_owned)).is_some());
}

#[test]
fn publish_header_options_derive_from_profile() {
    use ash_xfl_compile::PublishHeaderOptions;
    // No profile / no flash section: config defaults untouched.
    let empty = ash_xfl::PublishSettings { profiles: vec![] };
    assert_eq!(
        ash_xfl_compile::publish_header_options(&empty),
        Some(PublishHeaderOptions {
            compress: None,
            lzma: false,
            version: None
        })
    );
    // CompressMovie=0 -> FWS selection; Version sets exact byte.
    let mut flash = flash_props(Some(80));
    flash.compress_movie = Some(false);
    flash.version = Some(21);
    let opts = ash_xfl_compile::publish_header_options(&settings_with(flash)).expect("options");
    assert_eq!(opts.compress, Some(false));
    assert!(!opts.lzma);
    assert_eq!(opts.version, Some(21));
    // CompressMovie=1 + CompressionType=LZMA.
    let mut flash = flash_props(Some(80));
    flash.compress_movie = Some(true);
    flash.compression_type = Some(true);
    let opts = ash_xfl_compile::publish_header_options(&settings_with(flash)).expect("options");
    assert_eq!(opts.compress, Some(true));
    assert!(opts.lzma);
}

#[test]
fn document_class_matching_derived_lowers_mismatch_gates() {
    // Derived document class is `<pkg>.MainTimeline` (see
    // prepare_document_class). An authored DocumentClass
    // equal to it is a no-op; any other authored class is
    // a root override this lowering cannot honor -> gate.
    let lower_pkg = |document_class: &str| {
        let document = document_with_bitmap();
        let resolver: ash_xfl_compile::FileResolver<'static> =
            Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
        let mut flash = flash_props(Some(80));
        flash.document_class = Some(document_class.to_string());
        let lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&[], Some(resolver))
            .with_document_package("Test_fla".to_string())
            .with_publish_settings(settings_with(flash));
        let mut lowerer = lowerer;
        lowerer.document_tags(&document).is_some()
    };
    assert!(lower_pkg("Test_fla.MainTimeline"));
    assert!(!lower_pkg("com.example.Main"));
    assert!(!lower_pkg("MainTimeline"));
    // Authored DocumentClass with no known package cannot
    // be verified against the derived name -> gate.
    let mut flash = flash_props(Some(80));
    flash.document_class = Some("Test_fla.MainTimeline".to_string());
    assert!(lower_with(Some(settings_with(flash))).is_none());
}

#[test]
fn as3_strict_and_optimize_dispositions() {
    // AS3Strict derivation: authored 0/1 -> Some(bool);
    // absent -> None (unauthored); malformed -> gate.
    let mut strict0 = flash_props(Some(80));
    strict0.as3_strict = Some(false);
    assert_eq!(
        ash_xfl_compile::publish_as3_strict(&settings_with(strict0)),
        Some(Some(false))
    );
    let mut strict_bad = flash_props(Some(80));
    strict_bad
        .raw
        .insert("AS3Strict".to_string(), "banana".to_string());
    assert!(ash_xfl_compile::publish_as3_strict(&settings_with(strict_bad)).is_none());
    // AS3Optimize is caller-owned downstream (driver adapter
    // selection honors it on the wired path): authored values
    // lower, malformed text gates.
    let mut opt = flash_props(Some(80));
    opt.as3_optimize = Some(true);
    assert!(lower_with(Some(settings_with(opt))).is_some());
    let mut opt_off = flash_props(Some(80));
    opt_off.as3_optimize = Some(false);
    assert!(lower_with(Some(settings_with(opt_off))).is_some());
    let mut opt_bad = flash_props(Some(80));
    opt_bad
        .raw
        .insert("AS3Optimize".to_string(), "banana".to_string());
    assert!(lower_with(Some(settings_with(opt_bad))).is_none());
    assert_eq!(
        ash_xfl_compile::publish_as3_optimize(&settings_with(flash_props(Some(80)))),
        Some(None)
    );
}

#[test]
fn omit_trace_actions_dispositions() {
    // Authored true is owned downstream by timeline ABC
    // generation (proven-global statement trace calls are
    // stripped there); tag lowering no longer gates it.
    let mut on = flash_props(Some(80));
    on.omit_trace_actions = Some(true);
    assert_eq!(
        ash_xfl_compile::publish_omit_trace(&settings_with(on.clone())),
        Some(Some(true))
    );
    assert!(lower_with(Some(settings_with(on))).is_some());
    // Authored false lowers (today's behavior untouched).
    let mut off = flash_props(Some(80));
    off.omit_trace_actions = Some(false);
    assert_eq!(
        ash_xfl_compile::publish_omit_trace(&settings_with(off.clone())),
        Some(Some(false))
    );
    assert!(lower_with(Some(settings_with(off))).is_some());
    // Absent derives unauthored (outer Some, inner None).
    assert_eq!(
        ash_xfl_compile::publish_omit_trace(&settings_with(flash_props(Some(80)))),
        Some(None)
    );
    // Malformed authored text gates in derivation and in
    // document lowering alike (never silently dropped).
    let mut bad = flash_props(Some(80));
    bad.raw
        .insert("OmitTraceActions".to_string(), "banana".to_string());
    assert!(ash_xfl_compile::publish_omit_trace(&settings_with(bad.clone())).is_none());
    assert!(lower_with(Some(settings_with(bad))).is_none());
}

#[test]
fn publish_header_options_gate_malformed() {
    // Present-but-unparseable header settings gate loudly
    // (never silently dropped).
    let mut banana_compress = flash_props(Some(80));
    banana_compress
        .raw
        .insert("CompressMovie".to_string(), "banana".to_string());
    let mut banana_version = flash_props(Some(80));
    banana_version
        .raw
        .insert("Version".to_string(), "banana".to_string());
    let mut big_version = flash_props(Some(80));
    big_version.version = Some(300);
    let mut zero_version = flash_props(Some(80));
    zero_version.version = Some(0);
    for flash in [banana_compress, banana_version, big_version, zero_version] {
        let settings = settings_with(flash);
        assert!(ash_xfl_compile::publish_header_options(&settings).is_none());
        // And the document gate agrees.
        assert!(lower_with(Some(settings)).is_none());
    }
}

#[test]
fn document_class_mismatch_gates_scripted_before_generation() {
    // Root-override disposition (inventory):
    // a mismatched authored DocumentClass gates in
    // publish_gate BEFORE the timeline generator runs, so
    // no authored-class merging is ever attempted; the
    // derived-equal class lowers through the generator
    // exactly as unauthored. Flash publish merges timeline
    // code into an authored document class file — that
    // merging has no owner on this path (see docs gap).
    use std::cell::Cell;
    use std::rc::Rc;
    let lower_scripted = |document_class: &str| {
        let mut document = document_with_bitmap();
        document.timelines[0].layers[0].frames[0].script = Some("trace(1);".to_string());
        let calls = Rc::new(Cell::new(0usize));
        let generator_calls = Rc::clone(&calls);
        let generator: ash_xfl_compile::TimelineGenerator<'static> = Box::new(move |_| {
            generator_calls.set(generator_calls.get() + 1);
            Some(vec![1u8])
        });
        let mut flash = flash_props(Some(80));
        flash.document_class = Some(document_class.to_string());
        let resolver: ash_xfl_compile::FileResolver<'static> =
            Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
        let mut lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&[], Some(resolver))
            .with_timeline_generator(generator)
            .with_document_package("Test_fla".to_string())
            .with_publish_settings(settings_with(flash));
        let ok = lowerer.document_tags(&document).is_some();
        let classes: Vec<(String, u16)> = lowerer
            .timeline_classes()
            .iter()
            .map(|(name, id, _)| (name.clone(), *id))
            .collect();
        (ok, calls.get(), classes)
    };
    let (mismatch, mismatch_calls, _) = lower_scripted("com.example.Main");
    assert!(!mismatch, "mismatched authored class gates");
    assert_eq!(mismatch_calls, 0, "gate fires before generation");
    let (matched, matched_calls, classes) = lower_scripted("Test_fla.MainTimeline");
    assert!(matched, "derived-equal authored class lowers");
    assert_eq!(matched_calls, 1);
    assert_eq!(classes, vec![("Test_fla.MainTimeline".to_string(), 0)]);
}
