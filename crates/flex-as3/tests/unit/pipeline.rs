//! Full-pipeline ordering and no-op coverage (public API only).

use crate::fixtures::skin_part;
use crate::helpers::{new_extensions, types_of};
use flex_as3::ast::{render, Program};
use flex_as3::passes::{canonical_order, run_phase, ClassInfo, Extension, Phase, Slot};
use flex_as3::stub;
use std::collections::HashMap;

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-as3");
}

#[test]
fn pipeline_runs_in_canonical_order() {
    use std::cell::RefCell;
    use std::rc::Rc;
    struct Rec {
        slot: Slot,
        log: Rc<RefCell<Vec<u8>>>,
    }
    impl Extension for Rec {
        fn slot(&self) -> Slot {
            self.slot
        }
        fn parse1(
            &mut self,
            _p: &mut Program,
            _t: &HashMap<String, ClassInfo>,
        ) -> Vec<flex_as3::passes::Diag> {
            self.log.borrow_mut().push(self.slot.order());
            vec![]
        }
    }
    let log: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(vec![]));
    let mut records: Vec<Rec> = canonical_order()
        .into_iter()
        .rev() // register deliberately out of order
        .map(|s| Rec {
            slot: s,
            log: Rc::clone(&log),
        })
        .collect();
    let mut refs: Vec<&mut dyn Extension> = records
        .iter_mut()
        .map(|r| r as &mut dyn Extension)
        .collect();
    let mut program = Program::default();
    let types = HashMap::new();
    run_phase(&mut refs, Phase::Parse1, &mut program, &types);
    assert_eq!(*log.borrow(), vec![0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn real_extensions_cover_every_slot_once() {
    let exts = new_extensions();
    let mut slots: Vec<Slot> = exts.iter().map(|e| e.slot()).collect();
    slots.sort_by_key(flex_as3::passes::Slot::order);
    assert_eq!(slots, canonical_order());
    for slot in &slots {
        assert!(!slot.java_extension().is_empty());
    }
}

#[test]
fn full_pipeline_noop_on_plain_class() {
    // All real passes run over a plain class without touching it.
    let mut program = skin_part::plain();
    let before = render(&program);
    let types = types_of(&program);
    let mut exts = new_extensions();
    let mut refs: Vec<&mut dyn Extension> = exts
        .iter_mut()
        .map(|s| s.as_mut() as &mut dyn Extension)
        .collect();
    for phase in [Phase::Parse1, Phase::Parse2, Phase::Generate] {
        let diags = run_phase(&mut refs, phase, &mut program, &types);
        assert!(diags.is_empty(), "{phase:?}: {diags:?}");
    }
    assert_eq!(render(&program), before);
}
