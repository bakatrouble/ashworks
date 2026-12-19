//! Timeline-generator seam tests (Slice A): an injected fake
//! generator is invoked exactly once for a scripted-but-
//! otherwise-lowerable symbol (correct identity + frame
//! indices/sources), its bytes are recorded via
//! `timeline_classes()` on success, and every other path gates
//! exactly as before (no generator, generator declines,
//! scriptless twin never calls). Scripted+tweened timelines
//! lower through the seam (boundary follow-up): frame
//! scripts are frame-entry hooks, orthogonal to tween
//! interpolation.

use super::xfl::{
    frame_with, layer_with, rect_interior, shape_element, symbol_with, timeline_with,
};
use super::xfl_tween::{ball_symbol, instance, mover_symbol, placements_by_frame};
use flex_xfl::Matrix2d;
use flex_xfl_compile::{TimelineGenerator, TimelineIdentity};
use std::{cell::RefCell, rc::Rc};

type Calls = Rc<RefCell<Vec<(String, Vec<(u32, String)>)>>>;

fn fake_generator(calls: Calls, result: Option<Vec<u8>>) -> TimelineGenerator<'static> {
    Box::new(move |request| {
        let identity = match request.identity {
            TimelineIdentity::Symbol(name) => format!("Symbol:{name}"),
            TimelineIdentity::Document(name) => format!("Document:{name:?}"),
        };
        let frames = request
            .frames
            .iter()
            .map(|f| (f.frame_index, f.source.clone()))
            .collect();
        calls.borrow_mut().push((identity, frames));
        result.clone()
    })
}

fn scripted_symbol(name: &str, tweened: bool) -> flex_xfl::SymbolItem {
    let mut f0 = frame_with(
        vec![shape_element(rect_interior())],
        0,
        tweened.then_some("motion"),
    );
    f0.script = Some("stop(); shineTimer();".to_string());
    let mut f2 = frame_with(vec![], 2, None);
    f2.script = Some("gotoAndStop(1);".to_string());
    symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![f0, f2],
        )]),
    )
}

fn scriptless_twin(name: &str) -> flex_xfl::SymbolItem {
    symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    )
}

#[test]
fn scripted_symbol_with_generator_lowers_and_records_once() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), Some(vec![1, 2, 3]))),
    );
    let id = lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    assert!(lowerer.defs().iter().any(|t| matches!(
        t,
        swf::Tag::DefineSprite(s) if s.id == id
    )));
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1, "generator called exactly once");
    assert_eq!(calls[0].0, "Symbol:glitter/sparkle");
    assert_eq!(
        calls[0].1,
        vec![
            (0, "stop(); shineTimer();".to_string()),
            (2, "gotoAndStop(1);".to_string()),
        ]
    );
    assert_eq!(
        lowerer.timeline_classes(),
        [("sparkle".to_string(), id, vec![1, 2, 3])],
        "recorded under the simple class name with its sprite id"
    );
}

#[test]
fn scripted_symbol_without_generator_gates_as_before() {
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn generator_declining_gates() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), None)),
    );
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert_eq!(calls.borrow().len(), 1, "invoked once, declined");
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn scriptless_twin_never_calls_generator() {
    // Slice C control: sparkleSansShine-shaped scriptless symbol
    // lowers with a generator present and never invokes it.
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scriptless_twin("glitter/sparkleSansShine")];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), Some(vec![9]))),
    );
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(calls.borrow().is_empty());
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn scripted_tweened_symbol_lowers_and_records() {
    // Boundary follow-up (was the sparkle double-gate pin):
    // a motion span plus a frame script on the span-start
    // frame lowers through the seam — generator invoked
    // exactly once, class recorded, and the span still
    // interpolates per frame (mid-frame placement halfway).
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let start_m = Matrix2d {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    let end_m = Matrix2d {
        tx: 80.0,
        ty: 60.0,
        ..start_m
    };
    let mut mover = mover_symbol(
        instance(start_m, 1.0),
        instance(end_m, 0.5),
        4,
        "motion",
        None,
    );
    mover.timeline.as_mut().expect("timeline").layers[0].frames[0].script =
        Some("stop();".to_string());
    let symbols = vec![ball_symbol(), mover];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), Some(vec![1]))),
    );
    let id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("scripted+tweened lowers");
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1, "generator invoked exactly once");
    assert_eq!(calls[0].0, "Symbol:Mover");
    assert_eq!(calls[0].1, vec![(0, "stop();".to_string())]);
    assert_eq!(
        lowerer.timeline_classes(),
        [("Mover".to_string(), id, vec![1])],
        "class recorded under the simple class name"
    );
    let frames = placements_by_frame(&lowerer, id);
    assert_eq!(frames.len(), 5, "span frames plus the end keyframe");
    let mid = frames[2][0].matrix.expect("mid placement matrix");
    assert_eq!(mid.tx, swf::Twips::new(800), "frame 2 tx halfway");
    assert_eq!(mid.ty, swf::Twips::new(600), "frame 2 ty halfway");
}

#[test]
fn builder_attaches_generator_after_resolver_constructor() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, None)
        .with_timeline_generator(fake_generator(calls.clone(), Some(vec![7])));
    let id = lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    assert_eq!(calls.borrow().len(), 1);
    assert_eq!(
        lowerer.timeline_classes(),
        [("sparkle".to_string(), id, vec![7])]
    );
}

#[test]
fn document_scripts_still_gate_document_paths() {
    // Document-side boundary pin: the free document entry points
    // carry no generator and gate scripted main timelines
    // exactly as before (see integration spec).
    let mut f0 = frame_with(vec![shape_element(rect_interior())], 0, None);
    f0.script = Some("stop();".to_string());
    let doc = flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            flex_xfl::LayerType::Normal,
            vec![f0],
        )])],
    };
    assert!(flex_xfl_compile::lower_document(&doc, &[]).is_none());

    let dir = std::env::temp_dir().join(format!("flex-media-timeline-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    assert!(flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
