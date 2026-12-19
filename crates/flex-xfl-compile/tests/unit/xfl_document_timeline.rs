//! Document-timeline seam tests (Slice B): with a generator AND
//! a known document package, a scripted main timeline invokes
//! the generator exactly once (`Document("<pkg>_fla")` identity,
//! ordered frame scripts, stage instance-slot names) and records
//! (`<pkg>_fla.MainTimeline`, 0, abc). Every absent piece gates
//! exactly as before with zero invocations; scriptless and
//! tweened documents never invoke.

use super::xfl::{frame_with, layer_with, rect_interior, shape_element, timeline_with};
use flex_xfl_compile::{TimelineGenerator, TimelineIdentity};
use std::{cell::RefCell, rc::Rc};

type Calls = Rc<RefCell<Vec<(String, Vec<(u32, String)>, Vec<(String, String)>)>>>;

fn fake_generator(calls: Calls, result: Option<Vec<u8>>) -> TimelineGenerator<'static> {
    Box::new(move |request| {
        let identity = match request.identity {
            TimelineIdentity::Symbol(name) => format!("Symbol:{name}"),
            TimelineIdentity::Document(package) => format!("Document:{package}"),
        };
        let frames = request
            .frames
            .iter()
            .map(|f| (f.frame_index, f.source.clone()))
            .collect();
        calls.borrow_mut().push((
            identity,
            frames,
            request
                .instance_slots
                .iter()
                .map(|s| (s.name.clone(), s.type_qname.clone()))
                .collect(),
        ));
        result.clone()
    })
}

fn named_shape(name: &str) -> flex_xfl::TimelineElement {
    let mut el = shape_element(rect_interior());
    el.name = Some(name.to_string());
    el
}

fn document(frames: Vec<flex_xfl::Frame>) -> flex_xfl::DomDocument {
    flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            flex_xfl::LayerType::Normal,
            frames,
        )])],
    }
}

fn scripted_document(tweened: bool) -> flex_xfl::DomDocument {
    let mut f0 = frame_with(
        vec![named_shape("stats"), shape_element(rect_interior())],
        0,
        tweened.then_some("motion"),
    );
    f0.script = Some("stop();".to_string());
    document(vec![f0])
}

fn temp_package(dir_name: &str) -> (std::path::PathBuf, flex_xfl::XflPackage) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-doc-timeline-{}", std::process::id()))
        .join(dir_name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    (dir, package)
}

#[test]
fn package_and_generator_invokes_once_and_records() {
    // Directory stem derives BreathCounter_fla (Slice A rule).
    let (dir, package) = temp_package("BreathCounter.xfl");
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(false);
    let (tags, classes) = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &[],
        &package,
        fake_generator(calls.clone(), Some(vec![5, 6])),
    )
    .expect("lowered");
    assert!(!tags.is_empty());
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1, "generator invoked exactly once");
    assert_eq!(calls[0].0, "Document:BreathCounter_fla");
    assert_eq!(calls[0].1, vec![(0, "stop();".to_string())]);
    assert_eq!(calls[0].2, vec![("stats".to_string(), String::new())]);
    assert_eq!(
        classes,
        vec![("BreathCounter_fla.MainTimeline".to_string(), 0, vec![5, 6])]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_package_override_identity() {
    // Authored-case override path (EyeMakeup extracted-case pin).
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(false);
    let (_tags, classes) = flex_xfl_compile::lower_document_with_generator(
        &doc,
        &[],
        fake_generator(calls.clone(), Some(vec![1])),
        "eyeMakeupV1_fla",
    )
    .expect("lowered");
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "Document:eyeMakeupV1_fla");
    assert_eq!(
        classes,
        vec![("eyeMakeupV1_fla.MainTimeline".to_string(), 0, vec![1])]
    );
}

#[test]
fn no_package_name_gates_with_zero_invocations() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(false);
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_timeline_generator(
        &[],
        Some(fake_generator(calls.clone(), Some(vec![1]))),
    );
    assert!(lowerer.document_tags(&doc).is_none());
    assert!(calls.borrow().is_empty());
    assert!(lowerer.timeline_classes().is_empty());
    // And the pre-seam free entry gates as always.
    assert!(flex_xfl_compile::lower_document(&doc, &[]).is_none());
}

#[test]
fn scriptless_document_never_invoked() {
    let (dir, package) = temp_package("superbellyV8.xfl");
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = document(vec![frame_with(
        vec![shape_element(rect_interior())],
        0,
        None,
    )]);
    let (tags, classes) = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &[],
        &package,
        fake_generator(calls.clone(), Some(vec![1])),
    )
    .expect("lowered");
    assert!(!tags.is_empty());
    assert!(calls.borrow().is_empty());
    assert!(classes.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn declining_generator_gates() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(false);
    let result = flex_xfl_compile::lower_document_with_generator(
        &doc,
        &[],
        fake_generator(calls.clone(), None),
        "BreathCounter_fla",
    );
    assert!(result.is_none());
    assert_eq!(calls.borrow().len(), 1, "invoked once, declined");
}

#[test]
fn tweened_scripted_document_invokes_once() {
    // Boundary follow-up (was the document-side Tweened-wall
    // pin): scripted+tweened documents now invoke the
    // generator exactly once (frame scripts are orthogonal
    // to tween interpolation); this fixture's motion span
    // is itself malformed (end keyframe missing), so
    // lowering still gates — in span validation, not a
    // pre-generator wall.
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(true);
    let result = flex_xfl_compile::lower_document_with_generator(
        &doc,
        &[],
        fake_generator(calls.clone(), Some(vec![1])),
        "BreathCounter_fla",
    );
    assert!(result.is_none());
    assert_eq!(
        calls.borrow().len(),
        1,
        "generator invoked once (no tween wall)"
    );
}

fn text_element(name: &str, dynamic: bool) -> flex_xfl::TimelineElement {
    let mut el = shape_element(rect_interior());
    el.kind = flex_xfl::ElementKind::Text;
    el.shape = None;
    el.name = Some(name.to_string());
    el.text = Some(flex_xfl::TextData {
        dynamic,
        input: false,
        width: 0.0,
        height: 0.0,
        runs: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    });
    el
}

#[test]
fn typed_slot_derivation_rules() {
    use super::xfl::{instance_element, symbol_with, timeline_with};
    use flex_xfl::Matrix2d;

    let mut stats = symbol_with("stats", timeline_with(vec![]));
    stats.symbol_type = flex_xfl::SymbolType::MovieClip;
    let mut linked = symbol_with("Linked", timeline_with(vec![]));
    linked.symbol_type = flex_xfl::SymbolType::Graphic;
    linked.linkage_attrs.insert(
        "linkageClassName".to_string(),
        "com.example.LinkedThing".to_string(),
    );
    let symbols = vec![stats, linked];

    let mut inst_stats = instance_element("stats", Matrix2d::default());
    inst_stats.name = Some("stats".to_string());
    let mut inst_linked = instance_element("Linked", Matrix2d::default());
    inst_linked.name = Some("linked".to_string());
    let mut inst_missing = instance_element("Missing", Matrix2d::default());
    inst_missing.name = Some("missing".to_string());
    let mut inst_bitmap = instance_element("unused", Matrix2d::default());
    inst_bitmap.kind = flex_xfl::ElementKind::BitmapInstance;
    inst_bitmap.library_item_ref = None;
    inst_bitmap.bitmap_item_ref = Some("x.png".to_string());
    inst_bitmap.name = Some("bmp".to_string());

    let mut f0 = frame_with(
        vec![
            inst_stats,
            inst_linked,
            inst_missing,
            text_element("dyn", true),
            text_element("stat", false),
            inst_bitmap,
        ],
        0,
        None,
    );
    f0.script = Some("stop();".to_string());
    let doc = document(vec![f0]);

    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    // Invocation happens in prepare, before element lowering
    // (the unresolved instance may gate the doc afterwards —
    // the recorded slots are asserted either way).
    let _ = flex_xfl_compile::lower_document_with_generator(
        &doc,
        &symbols,
        fake_generator(calls.clone(), Some(vec![1])),
        "BreathCounter_fla",
    );
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].2,
        vec![
            ("stats".to_string(), "flash.display.MovieClip".to_string()),
            ("linked".to_string(), "com.example.LinkedThing".to_string()),
            ("missing".to_string(), String::new()),
            ("dyn".to_string(), "flash.text.TextField".to_string()),
            ("stat".to_string(), "flash.display.MovieClip".to_string()),
            ("bmp".to_string(), String::new()),
        ]
    );
}

#[test]
fn corpus_breathcounter_stats_slot_typed() {
    // Corpus pin (env-gated like the flex-xfl corpus tests): the
    // BreathCounter document's sole named stage instance is the
    // `stats` symbol instance, typed flash.display.MovieClip in
    // the paired dump.
    let Ok(root) = std::env::var("FLEX_XFL_CORPUS") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let mut stack = vec![root];
    let mut found = None;
    while let Some(dir) = stack.pop() {
        if dir.file_name().is_some_and(|n| n == "BreathCounter.xfl")
            && dir.join("DOMDocument.xml").exists()
        {
            found = Some(dir);
            break;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    stack.push(entry.path());
                }
            }
        }
    }
    let Some(dir) = found else {
        return;
    };
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let _ = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &symbols,
        &package,
        fake_generator(calls.clone(), Some(vec![])),
    );
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1, "BreathCounter document script invokes once");
    assert_eq!(calls[0].0, "Document:BreathCounter_fla");
    assert_eq!(
        calls[0].2,
        vec![("stats".to_string(), "flash.display.MovieClip".to_string())]
    );
}
