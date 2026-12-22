// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Graph.getLoops` detection walk and
//! `translatePartGetStack`, over the stub source in
//! `graph_test` (split for the <400-line layout limit).

use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph_part::GraphPart;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::translate_stack::TranslateStack;

use crate::graph_test::{StubCode, StubInsn, link};
use ffdec_lib::graph::graph::finalize::get_loops;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::translate_part::translate_part_get_stack;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::loop_::LoopRef;
use ffdec_lib::graph::throw_state::ThrowState;

#[test]
fn get_loops_detects_back_edge_loop() {
    let code = StubCode::rc(vec![
        StubInsn::nop(),
        StubInsn::nop(),
        StubInsn::nop(),
        StubInsn::nop(),
    ]);
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let ld = BaseLocalDataBase::new();

    // p0 -> p1 -> p2 -> p1 (back edge), p2 -> p3 (exit).
    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    let p2 = GraphPart::new(2, 2);
    let p3 = GraphPart::new(3, 3);
    link(&p0, std::slice::from_ref(&p1));
    link(&p1, std::slice::from_ref(&p2));
    link(&p2, &[p1.clone(), p3.clone()]);

    let mut loops: Vec<LoopRef> = Vec::new();
    let mut throw_states: Vec<ThrowState> = Vec::new();
    get_loops(&mut graph, &ld, &p0, &mut loops, &mut throw_states, None);

    assert_eq!(loops.len(), 1);
    let found = loops[0].borrow();
    assert!(
        found
            .loop_continue
            .as_ref()
            .is_some_and(|part| Rc::ptr_eq(part, &p1))
    );
    assert!(
        found
            .loop_break
            .as_ref()
            .is_some_and(|part| Rc::ptr_eq(part, &p3))
    );
    // getLoops clears phases again after the walk (Java).
    assert_eq!(found.phase, 0);
}

#[test]
fn translate_part_get_stack_pops_pushed_item() {
    let code = StubCode::rc_pushing(vec![StubInsn::nop()]);
    let graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let local_data: Rc<std::cell::RefCell<dyn BaseLocalData>> =
        Rc::new(std::cell::RefCell::new(BaseLocalDataBase::new()));
    let part = GraphPart::new(0, 0);
    let mut stack = TranslateStack::new(None);

    let popped = translate_part_get_stack(&graph, &local_data, &part, &stack, 0)
        .expect("translate_part_get_stack");
    let popped = popped.expect("a pushed item");
    assert!(
        with_item(popped, |item| item
            .as_any()
            .downcast_ref::<TrueItem>()
            .is_some())
        .unwrap_or_default()
    );
    // The caller's stack is untouched (Java clones it).
    assert!(stack.peek_rc().is_none());
}
