//! Timeline-generator seam tests (Slice A): an injected fake
//! generator is invoked exactly once for a scripted-but-
//! otherwise-lowerable symbol (correct identity + frame
//! indices/sources), its bytes are recorded via
//! `timeline_classes()` on success, and every other path gates
//! exactly as before (no generator, generator declines,
//! tweened script, scriptless twin never calls).

use super::xfl::{
    frame_with, layer_with, rect_interior, shape_element, symbol_with, timeline_with,
};
use flex_media::{TimelineGenerator, TimelineIdentity};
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
    let mut lowerer = flex_media::Lowerer::new_with_timeline_generator(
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
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn generator_declining_gates() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_media::Lowerer::new_with_timeline_generator(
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
    let mut lowerer = flex_media::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), Some(vec![9]))),
    );
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(calls.borrow().is_empty());
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn scripted_tweened_symbol_gates_without_calling() {
    // Sparkle double-gate pin: the tween wall gates before the
    // generator is invoked.
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", true)];
    let mut lowerer = flex_media::Lowerer::new_with_timeline_generator(
        &symbols,
        Some(fake_generator(calls.clone(), Some(vec![1]))),
    );
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(calls.borrow().is_empty());
    assert!(lowerer.timeline_classes().is_empty());
}

#[test]
fn builder_attaches_generator_after_resolver_constructor() {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let symbols = vec![scripted_symbol("glitter/sparkle", false)];
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, None)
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
    assert!(flex_media::lower_document(&doc, &[]).is_none());

    let dir = std::env::temp_dir().join(format!("flex-media-timeline-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    assert!(flex_media::lower_document_with_package(&doc, &[], &package).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
