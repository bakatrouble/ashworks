//! Every document gate names its cause: the lowering
//! reason (`Lowerer::gate_reason`) and the publish-settings
//! diagnostic say which file, key or item is unusable and why,
//! never a bare "unsupported" message.

use super::xfl::{frame_with, instance_element, layer_with, timeline_with};
use ash_xfl::{Matrix2d, MediaItem, MediaKind};
use std::collections::BTreeMap;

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

fn document(media: Vec<MediaItem>, bitmap: Option<&str>) -> ash_xfl::DomDocument {
    let timelines = bitmap.map_or_else(Vec::new, |source| {
        let mut el = instance_element("unused", Matrix2d::default());
        el.kind = ash_xfl::ElementKind::BitmapInstance;
        el.library_item_ref = None;
        el.bitmap_item_ref = Some(source.to_string());
        el.name = None;
        el.color = None;
        vec![timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )])]
    });
    ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: BTreeMap::new(),
        folders: vec![],
        media,
        fonts: vec![],
        symbol_includes: vec![],
        timelines,
    }
}

fn bitmap_item(name: &str) -> MediaItem {
    MediaItem {
        kind: MediaKind::Bitmap,
        name: Some(name.to_string()),
        href: Some(name.to_string()),
        compression_type: None,
        quality: None,
        raw_attrs: BTreeMap::new(),
    }
}

fn reason_for(
    doc: &ash_xfl::DomDocument,
    files: &'static [(&'static str, &'static [u8])],
    settings: Option<ash_xfl::PublishSettings>,
) -> String {
    let resolver: ash_xfl_compile::FileResolver<'static> = Box::new(move |name| {
        files
            .iter()
            .find_map(|(n, bytes)| (*n == name).then(|| bytes.to_vec()))
    });
    let mut lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&[], Some(resolver));
    if let Some(settings) = settings {
        lowerer = lowerer.with_publish_settings(settings);
    }
    assert!(lowerer.document_tags(doc).is_none(), "document must gate");
    lowerer
        .gate_reason()
        .expect("a gated document records a reason")
        .to_string()
}

#[test]
fn missing_bitmap_file_names_item_and_entry() {
    let doc = document(vec![bitmap_item("img.png")], Some("img.png"));
    let reason = reason_for(&doc, &[], None);
    assert!(reason.contains("bitmap 'img.png'"), "{reason}");
    assert!(reason.contains("missing or unreadable"), "{reason}");
}

#[test]
fn undecodable_bitmap_names_item_and_decoder_error() {
    let doc = document(vec![bitmap_item("img.png")], Some("img.png"));
    let reason = reason_for(&doc, &[("img.png", b"not an image")], None);
    assert!(reason.contains("bitmap 'img.png'"), "{reason}");
    assert!(reason.contains("not decodable"), "{reason}");
}

#[test]
fn document_without_timelines_names_the_element() {
    let doc = document(vec![], None);
    let reason = reason_for(&doc, &[], None);
    assert!(reason.contains("no <timelines>"), "{reason}");
}

#[test]
fn malformed_publish_keys_are_named_with_their_value() {
    for (key, value, needle) in [
        ("AS3Strict", "maybe", "AS3Strict='maybe'"),
        ("AS3Optimize", "x", "AS3Optimize='x'"),
        ("OmitTraceActions", "?", "OmitTraceActions='?'"),
        ("Quality", "banana", "Quality='banana'"),
        ("CompressMovie", "zip", "CompressMovie='zip'"),
        ("Version", "300", "Version"),
    ] {
        let mut flash = ash_xfl::PublishFlashProps::default();
        flash.raw.insert(key.to_string(), value.to_string());
        let problem = ash_xfl_compile::publish_settings_problem(&settings_with(flash));
        assert!(problem.contains(needle), "{key}: {problem}");
        assert!(problem.contains("PublishSettings.xml"), "{key}: {problem}");
    }
}

#[test]
fn publish_gates_in_the_lowerer_name_their_setting() {
    let doc = document(vec![], None);
    let sounds = ash_xfl::PublishFlashProps {
        override_sounds: true,
        ..Default::default()
    };
    assert!(reason_for(&doc, &[], Some(settings_with(sounds))).contains("OverrideSounds"));
    let mut quality = ash_xfl::PublishFlashProps::default();
    quality
        .raw
        .insert("Quality".to_string(), "banana".to_string());
    assert!(reason_for(&doc, &[], Some(settings_with(quality))).contains("Quality='banana'"));
    let class = ash_xfl::PublishFlashProps {
        document_class: Some("com.example.Main".to_string()),
        ..Default::default()
    };
    assert!(reason_for(&doc, &[], Some(settings_with(class))).contains("DocumentClass"));
}
