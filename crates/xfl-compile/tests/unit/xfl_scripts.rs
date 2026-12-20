//! Frame-script surfacing tests (`Lowerer::symbol_frame_scripts`):
//! read-only `Frame.script` exposure for the compiler's
//! timeline-class generation; sprite gating unchanged.

use super::xfl::{
    frame_with, layer_with, rect_interior, shape_element, symbol_with, timeline_with,
};

fn document_with(frames: Vec<ash_xfl::Frame>) -> ash_xfl::DomDocument {
    ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            ash_xfl::LayerType::Normal,
            frames,
        )])],
    }
}

#[test]
fn frame_scripts_surface_in_frame_order() {
    // Mirrors paired sparkle (EyeMakeup): frame-0 script with
    // stop()/shineTimer() + function decls, frame-94 script
    // gotoAndStop(1). Surfacing is read-only: gating unchanged.
    let mut f0 = frame_with(vec![], 0, None);
    f0.script = Some(
        "import flash.events.TimerEvent;\nstop();\nshineTimer();\n\
         function shineTimer():void {}\nfunction getRandomInt(max) { return 0; }"
            .to_string(),
    );
    let mut f94 = frame_with(vec![], 94, Some("motion"));
    f94.script = Some("gotoAndStop(1);".to_string());
    let sparkle_like = symbol_with(
        "sparkle",
        timeline_with(vec![layer_with(
            "Shine",
            ash_xfl::LayerType::Normal,
            vec![f0, f94],
        )]),
    );
    let plain = symbol_with(
        "Plain",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(vec![], 0, None)],
        )]),
    );
    let symbols = vec![sparkle_like, plain];
    let lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let scripts = lowerer.symbol_frame_scripts(&symbols[0]);
    assert_eq!(scripts.len(), 2);
    assert_eq!(scripts[0].frame_index, 0);
    assert!(scripts[0].source.contains("stop();"));
    assert!(scripts[0].source.contains("shineTimer();"));
    assert_eq!(
        scripts[1],
        ash_xfl_compile::FrameScript {
            frame_index: 94,
            source: "gotoAndStop(1);".to_string(),
        }
    );
    assert!(lowerer.symbol_frame_scripts(&symbols[1]).is_empty());
    // Gating unchanged: scripted/tweened timelines still gate.
    let mut gated = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(gated.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn document_frame_scripts_surface_in_frame_order() {
    // Mirrors corpus DOMDocument scripts (main timeline frame 0).
    let mut f3 = frame_with(vec![], 3, None);
    f3.script = Some("gotoAndStop(1);".to_string());
    let mut f0 = frame_with(vec![shape_element(rect_interior())], 0, None);
    f0.script = Some("stop();".to_string());
    let doc = document_with(vec![f3, f0]);
    let scripts = ash_xfl_compile::document_frame_scripts(&doc);
    assert_eq!(
        scripts,
        vec![
            ash_xfl_compile::FrameScript {
                frame_index: 0,
                source: "stop();".to_string(),
            },
            ash_xfl_compile::FrameScript {
                frame_index: 3,
                source: "gotoAndStop(1);".to_string(),
            },
        ]
    );
    // Gating unchanged: a scripted main timeline still gates
    // lower_document (timeline_tags script check).
    assert!(ash_xfl_compile::lower_document(&doc, &[]).is_none());
}

#[test]
fn scriptless_document_yields_no_frame_scripts() {
    let doc = document_with(vec![frame_with(vec![], 0, None)]);
    assert!(ash_xfl_compile::document_frame_scripts(&doc).is_empty());
}

fn linkage_symbol(name: &str, class: &str, script: Option<&str>) -> ash_xfl::SymbolItem {
    let mut frame = frame_with(vec![], 0, None);
    frame.script = script.map(str::to_string);
    let mut symbol = symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame],
        )]),
    );
    symbol
        .linkage_attrs
        .insert("linkageClassName".to_string(), class.to_string());
    symbol
        .linkage_attrs
        .insert("linkageExportForAS".to_string(), "true".to_string());
    symbol
}

#[test]
fn linkage_owned_symbol_lowers_without_generator_and_binds() {
    // Exported linkage symbol with a DOM frame script: the
    // script is owned by the compiled linkage class, so
    // lowering needs no timeline generator, generates no twin,
    // force-defines the sprite, and records the binding.
    let widget = linkage_symbol("Widget", "app.Widget", Some("stop();"));
    let symbols = vec![widget];
    let doc = document_with(vec![frame_with(vec![], 0, None)]);
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let tags = lowerer.document_tags(&doc).expect("linkage doc lowers");
    assert!(lowerer.timeline_classes().is_empty());
    let bindings = lowerer.linkage_bindings();
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0].0, "app.Widget");
    let sprite_id = bindings[0].1;
    assert!(
        tags.iter().any(|tag| matches!(
            tag,
            swf::Tag::DefineSprite(sprite) if sprite.id == sprite_id
        )),
        "binding char defined"
    );
    // Unlinked scripted symbol still gates without a generator.
    let plain = symbol_with(
        "Plain",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![{
                let mut f = frame_with(vec![], 0, None);
                f.script = Some("stop();".to_string());
                f
            }],
        )]),
    );
    let plain_symbols = vec![plain];
    // Placed, the unlinked scripted symbol gates (no generator);
    // unplaced it is simply absent (force-lower skips it above).
    let placed = document_with(vec![frame_with(
        vec![super::xfl::instance_element(
            "Plain",
            ash_xfl::Matrix2d::default(),
        )],
        0,
        None,
    )]);
    let mut gated = ash_xfl_compile::Lowerer::new(&plain_symbols);
    assert!(gated.document_tags(&placed).is_none());
}

fn settings_with_document_class(class: &str) -> ash_xfl::PublishSettings {
    let flash = ash_xfl::PublishFlashProps {
        document_class: Some(class.to_string()),
        ..Default::default()
    };
    ash_xfl::PublishSettings {
        profiles: vec![ash_xfl::PublishProfile {
            name: Some("Default".to_string()),
            current: true,
            format: None,
            flash: Some(flash),
            html: None,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

#[test]
fn authored_document_class_override_lowers_without_generation() {
    let mut frame = frame_with(vec![], 0, None);
    frame.script = Some("stop();".to_string());
    let doc = document_with(vec![frame]);
    // Matching override: lowers with scripts allowed, nothing generated.
    let lowerer = ash_xfl_compile::Lowerer::new(&[])
        .with_document_package("Test_fla".to_string())
        .with_authored_document_class("DT".to_string())
        .with_publish_settings(settings_with_document_class("DT"));
    let mut lowerer = lowerer;
    assert!(lowerer.document_tags(&doc).is_some());
    assert!(lowerer.timeline_classes().is_empty());
    // Mismatched authored class still gates.
    let lowerer = ash_xfl_compile::Lowerer::new(&[])
        .with_document_package("Test_fla".to_string())
        .with_authored_document_class("Other".to_string())
        .with_publish_settings(settings_with_document_class("DT"));
    let mut lowerer = lowerer;
    assert!(lowerer.document_tags(&doc).is_none());
}

#[test]
fn linkage_sound_allocates_char_and_binding() {
    let mut media = ash_xfl::MediaItem {
        kind: ash_xfl::MediaKind::Sound,
        name: Some("Sounds/x.wav".to_string()),
        href: Some("Sounds/x.wav".to_string()),
        compression_type: None,
        quality: None,
        raw_attrs: std::collections::BTreeMap::new(),
    };
    media
        .raw_attrs
        .insert("linkageClassName".to_string(), "sfxX".to_string());
    media
        .raw_attrs
        .insert("linkageExportForAS".to_string(), "true".to_string());
    media
        .raw_attrs
        .insert("format".to_string(), "22kHz 16bit Mono".to_string());
    media
        .raw_attrs
        .insert("sampleCount".to_string(), "100".to_string());
    let mut doc = document_with(vec![frame_with(vec![], 0, None)]);
    doc.media = vec![media];
    let resolver: ash_xfl_compile::FileResolver<'static> = Box::new(|_| Some(vec![0u8; 200]));
    let mut lowerer = ash_xfl_compile::Lowerer::new_with_resolver(&[], Some(resolver));
    let tags = lowerer.document_tags(&doc).expect("sound doc lowers");
    let bindings = lowerer.linkage_bindings();
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0].0, "sfxX");
    assert!(tags.iter().any(|tag| matches!(
        tag,
        swf::Tag::DefineSound(sound) if sound.id == bindings[0].1
    )));
}
