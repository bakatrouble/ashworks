//! XFL adapter (§4/§8.2 payload-local half): the timeline
//! generator closure and document lowering through
//! `adapters::xfl` with a synthetic document.

use std::fmt::Write as _;

use flex_compiler_core::abc_emit::EmitOptions;
use flex_compiler_core::adapters::xfl;
use flex_media::{TimelineIdentity, TimelineRequest, TimelineSlot};
use flex_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, Frame, Layer, LayerType, Matrix2d, ShapeEdge,
    ShapeInterior, StrokeStyleEntry, Timeline, TimelineElement,
};

fn rect_interior() -> ShapeInterior {
    ShapeInterior {
        matrix: Some(Matrix2d {
            tx: 2.15,
            ty: -13.45,
            ..Matrix2d::default()
        }),
        fills: vec![FillStyleEntry {
            index: 1,
            fill: FillKind::Solid {
                color: Some("#D6D6D6".to_string()),
                alpha: None,
            },
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![StrokeStyleEntry {
            index: 1,
            weight: Some(1.0),
            paint: FillKind::Solid {
                color: Some("#000000".to_string()),
                alpha: None,
            },
            stroke_raw_attrs: [("scaleMode".to_string(), "normal".to_string())].into(),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        edges: vec![ShapeEdge {
            fill_style_0: 0,
            fill_style_1: 1,
            stroke_style: 1,
            segments: vec![
                EdgeSegment::MoveTo(0.0, 0.0),
                EdgeSegment::LineTo(906.0, 0.0),
                EdgeSegment::LineTo(906.0, 447.0),
                EdgeSegment::LineTo(0.0, 447.0),
                EdgeSegment::LineTo(0.0, 0.0),
            ],
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

fn shape_element(name: Option<&str>) -> TimelineElement {
    TimelineElement {
        kind: flex_xfl::ElementKind::Shape,
        library_item_ref: None,
        name: name.map(str::to_string),
        color: None,
        bitmap_item_ref: None,
        matrix: None,
        child_names: vec![],
        text_content: None,
        text: None,
        shape: Some(Box::new(rect_interior())),
        filters: vec![],
        button_actionscript: None,
        clip_actionscript: None,
        members: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn scripted_document() -> flex_xfl::DomDocument {
    let mut frame = Frame {
        index: 0,
        duration: 1,
        tween_type: None,
        label: None,
        script: Some("var breathInv:int = 0;\nstop();".to_string()),
        sound_envelope: vec![],
        has_morph_hints: false,
        morph_hints: vec![],
        stored_morph: None,
        motion_object: None,
        elements: vec![shape_element(Some("stats")), shape_element(None)],
        raw_attrs: std::collections::BTreeMap::new(),
    };
    frame.script = Some("var breathInv:int = 0;\nstop();".to_string());
    flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![Timeline {
            name: Some("Main".to_string()),
            layers: vec![Layer {
                name: Some("Main".to_string()),
                layer_type: LayerType::Normal,
                parent_layer_index: None,
                frames: vec![frame],
                children: vec![],
                raw_attrs: std::collections::BTreeMap::new(),
            }],
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

fn temp_package(dir_name: &str) -> (std::path::PathBuf, flex_xfl::XflPackage) {
    let dir = std::env::temp_dir()
        .join(format!("flex-core-xfl-adapter-{}", std::process::id()))
        .join(dir_name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    (dir, package)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn document_lowering_invokes_payload_variant_once() {
    let (dir, package) = temp_package("BreathCounter.xfl");
    let doc = scripted_document();
    let (tags, classes) = xfl::lower_document(&doc, &[], &package, &EmitOptions::default(), None)
        .expect("scripted document lowers with payload generator");
    assert!(!tags.is_empty());
    assert_eq!(classes.len(), 1, "one document timeline class");
    let (name, id, abc) = &classes[0];
    assert_eq!(name, "BreathCounter_fla.MainTimeline");
    assert_eq!(*id, 0);
    assert!(contains(abc, b"MainTimeline"), "qualified class name");
    assert!(contains(abc, b"stats"), "instance slot trait");
    assert!(contains(abc, b"breathInv"), "script var slot");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn document_package_override_wins_over_path_stem() {
    let (dir, package) = temp_package("EyeMakeupV1.xfl");
    let doc = scripted_document();
    let (_tags, classes) = xfl::lower_document(
        &doc,
        &[],
        &package,
        &EmitOptions::default(),
        Some("eyeMakeupV1_fla"),
    )
    .expect("override package lowers");
    assert_eq!(classes[0].0, "eyeMakeupV1_fla.MainTimeline");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_package_with_jobs_matches_serial_and_default() {
    // Jobs pass-down: serial (1), capped (4) and the
    // default entry must resolve identical symbols in
    // include order.
    let (dir, _package) = temp_package("JobsPkg.xfl");
    let mut doc_xml =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMDocument><symbols>");
    for i in 0..10 {
        let _ = write!(doc_xml, "<Include href=\"LIBRARY/Sym{i}.xml\"/>");
    }
    doc_xml.push_str("</symbols></DOMDocument>\n");
    std::fs::write(dir.join("DOMDocument.xml"), &doc_xml).unwrap();
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    for i in 0..10 {
        std::fs::write(
            dir.join(format!("LIBRARY/Sym{i}.xml")),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DOMSymbolItem name=\"Sym{i}\" symbolType=\"graphic\"/>\n"
            ),
        )
        .unwrap();
    }
    let names = |symbols: &Vec<flex_xfl::SymbolItem>| {
        symbols
            .iter()
            .map(|s| s.name.clone().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let (_, _, serial) = xfl::open_package_with_jobs(&dir, 1).unwrap();
    let (_, _, parallel) = xfl::open_package_with_jobs(&dir, 4).unwrap();
    let (_, _, default) = xfl::open_package(&dir).unwrap();
    assert_eq!(serial, parallel);
    assert_eq!(serial, default);
    assert_eq!(names(&serial).len(), 10);
    assert_eq!(names(&serial)[0], "Sym0");
    assert_eq!(names(&serial)[9], "Sym9");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generator_symbol_identity_reduces_to_simple_name() {
    let generator = xfl::timeline_generator(EmitOptions::default());
    let frames = [flex_media::FrameScript {
        frame_index: 0,
        source: "stop();".to_string(),
    }];
    let request = TimelineRequest {
        identity: TimelineIdentity::Symbol("glitter/sparkle"),
        frames: &frames,
        instance_slots: &[],
    };
    let abc = generator(&request).expect("symbol timeline generated");
    assert!(contains(&abc, b"sparkle"), "simple class name");
    assert!(!contains(&abc, b"glitter"), "no package leakage");
}

#[test]
fn generator_document_identity_uses_qualified_variant() {
    let generator = xfl::timeline_generator(EmitOptions::default());
    let frames = [flex_media::FrameScript {
        frame_index: 0,
        source: "stop();".to_string(),
    }];
    let slots = [TimelineSlot {
        name: "stats".to_string(),
        type_qname: "flash.display.MovieClip".to_string(),
    }];
    let request = TimelineRequest {
        identity: TimelineIdentity::Document("BreathCounter_fla"),
        frames: &frames,
        instance_slots: &slots,
    };
    let abc = generator(&request).expect("document timeline generated");
    assert!(contains(&abc, b"BreathCounter_fla"), "document package");
    assert!(contains(&abc, b"MainTimeline"), "document class");
    assert!(contains(&abc, b"stats"), "instance slot");
}
