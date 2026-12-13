//! Document-timeline seam tests (Slice B): with a generator AND
//! a known document package, a scripted main timeline invokes
//! the generator exactly once (`Document("<pkg>_fla")` identity,
//! ordered frame scripts, stage instance-slot names) and records
//! (`<pkg>_fla.MainTimeline`, 0, abc). Every absent piece gates
//! exactly as before with zero invocations; scriptless and
//! tweened documents never invoke.

use super::xfl::{frame_with, layer_with, rect_interior, shape_element, timeline_with};
use flex_media::{TimelineGenerator, TimelineIdentity};
use std::{cell::RefCell, rc::Rc};

type Calls = Rc<RefCell<Vec<(String, Vec<(u32, String)>, Vec<String>)>>>;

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
        calls
            .borrow_mut()
            .push((identity, frames, request.instance_slots.to_vec()));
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
    let (tags, classes) = flex_media::lower_document_with_package_and_generator(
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
    assert_eq!(calls[0].2, vec!["stats".to_string()]);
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
    let (_tags, classes) = flex_media::lower_document_with_generator(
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
    let mut lowerer = flex_media::Lowerer::new_with_timeline_generator(
        &[],
        Some(fake_generator(calls.clone(), Some(vec![1]))),
    );
    assert!(lowerer.document_tags(&doc).is_none());
    assert!(calls.borrow().is_empty());
    assert!(lowerer.timeline_classes().is_empty());
    // And the pre-seam free entry gates as always.
    assert!(flex_media::lower_document(&doc, &[]).is_none());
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
    let (tags, classes) = flex_media::lower_document_with_package_and_generator(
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
    let result = flex_media::lower_document_with_generator(
        &doc,
        &[],
        fake_generator(calls.clone(), None),
        "BreathCounter_fla",
    );
    assert!(result.is_none());
    assert_eq!(calls.borrow().len(), 1, "invoked once, declined");
}

#[test]
fn tweened_scripted_document_never_invoked() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let doc = scripted_document(true);
    let result = flex_media::lower_document_with_generator(
        &doc,
        &[],
        fake_generator(calls.clone(), Some(vec![1])),
        "BreathCounter_fla",
    );
    assert!(result.is_none());
    assert!(calls.borrow().is_empty());
}
