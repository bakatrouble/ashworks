// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-5e tests: `Graph.printGraph` (linear walk + script-end
//! append, loop entry/handleLoop over a self-edge loop) and
//! `Graph.handleSwitch` (independent terminal cases), over the
//! stub source in `graph_test` (split for the <400-line layout
//! gate).

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph::cmd_list::{CmdList, cmd_list_new, cmd_push, cmd_snapshot};
use ffdec_lib::graph::graph::loop_local_data::LoopLocalData;
use ffdec_lib::graph::graph::print_state::PrintCx;
use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::{Loop, LoopRef};
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::default_item::DefaultItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::universal_loop_item::UniversalLoopItem;
use ffdec_lib::graph::throw_state::ThrowState;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::helpers::reference::Reference;

use crate::graph_test::{StubCode, StubInsn, link};

/// Builds the `printGraph` context with test-owned storage;
/// the storage outlives the call in each test via locals kept
/// after construction (see `PrintCx` borrows).
struct CxStorage {
    has_empty: Reference<bool>,
    found_gotos: Vec<GotoItem>,
    part_codes: Vec<(GraphPartRef, CmdList)>,
    part_code_pos: Vec<(GraphPartRef, i32)>,
    visited: Vec<GraphPartRef>,
    loops: Vec<LoopRef>,
    throw_states: Vec<ThrowState>,
}

impl CxStorage {
    fn new() -> Self {
        Self {
            has_empty: Reference::new(false),
            found_gotos: Vec::new(),
            part_codes: Vec::new(),
            part_code_pos: Vec::new(),
            visited: Vec::new(),
            loops: Vec::new(),
            throw_states: Vec::new(),
        }
    }

    fn cx<'a>(
        &'a mut self,
        local_data: &'a Rc<RefCell<dyn BaseLocalData>>,
        all_parts: &'a [GraphPartRef],
    ) -> PrintCx<'a> {
        PrintCx {
            has_empty_stack_pops: &self.has_empty,
            found_gotos: &mut self.found_gotos,
            part_codes: &mut self.part_codes,
            part_code_pos: &mut self.part_code_pos,
            visited: &mut self.visited,
            local_data,
            all_parts,
            loops: &mut self.loops,
            throw_states: &mut self.throw_states,
            static_operation: 0,
            path: None,
        }
    }
}

fn local_data_cell() -> Rc<RefCell<dyn BaseLocalData>> {
    Rc::new(RefCell::new(BaseLocalDataBase::new()))
}

#[test]
fn print_graph_linear_appends_script_end() {
    let code = StubCode::rc(vec![StubInsn::nop(), StubInsn::nop(), StubInsn::exit()]);
    let mut graph = Graph::new(None, Some(code.clone()), Vec::new(), 0);
    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    let p2 = GraphPart::new(2, 2);
    link(&p0, std::slice::from_ref(&p1));
    link(&p1, std::slice::from_ref(&p2));
    let all_parts = vec![p0.clone(), p1.clone(), p2.clone()];
    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    let mut stack = TranslateStack::new(None);

    let ret = {
        let mut cx = storage.cx(&local_data, &all_parts);
        graph.print_graph(
            &mut cx,
            &mut stack,
            None,
            Some(p0.clone()),
            None,
            None,
            None,
            0,
        )
    };
    let items = cmd_snapshot(&ret);
    assert!(
        items
            .iter()
            .any(|item| item.as_any().downcast_ref::<ScriptEndItem>().is_some()),
        "linear printGraph ends with ScriptEndItem, got {} items",
        items.len()
    );
    // All three parts were visited exactly once.
    assert_eq!(storage.visited.len(), 3);
}

#[test]
fn print_graph_self_loop_wraps_body_in_loop_item() {
    let code = StubCode::rc_emitting(vec![StubInsn::nop(), StubInsn::exit()]);
    let mut graph = Graph::new(None, Some(code.clone()), Vec::new(), 0);
    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    // p0 -> p1 -> p1 (self-edge loop, no exit part).
    link(&p0, std::slice::from_ref(&p1));
    link(&p1, std::slice::from_ref(&p1));
    let all_parts = vec![p0.clone(), p1.clone()];

    let ld = BaseLocalDataBase::new();
    let mut loops: Vec<LoopRef> = Vec::new();
    let mut throw_states: Vec<ThrowState> = Vec::new();
    graph.get_loops(&ld, &p0, &mut loops, &mut throw_states, None);
    assert_eq!(loops.len(), 1, "self-edge detected as one loop");

    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    storage.loops = loops;
    let mut stack = TranslateStack::new(None);
    let ret = {
        let mut cx = storage.cx(&local_data, &all_parts);
        graph.print_graph(
            &mut cx,
            &mut stack,
            None,
            Some(p0.clone()),
            None,
            None,
            None,
            0,
        )
    };
    let items = cmd_snapshot(&ret);
    let loop_item = items
        .iter()
        .find(|item| item.as_any().downcast_ref::<UniversalLoopItem>().is_some())
        .expect("ret contains the (possibly re-typed) loop item placeholder");
    assert!(
        loop_item
            .as_any()
            .downcast_ref::<UniversalLoopItem>()
            .is_some(),
        "unrecognized nop body stays a UniversalLoopItem"
    );

    // The loop body (captured through handleLoop's write-back)
    // ends with the continue emitted at the loop boundary.
    let mut owned = cmd_snapshot(&ret);
    let universal = owned
        .iter_mut()
        .find_map(|item| item.as_any_mut().downcast_mut::<UniversalLoopItem>())
        .expect("universal loop item");
    let commands = universal.take_commands();
    // The emitted body item survives handleLoop; the trailing
    // boundary ContinueItem is stripped by
    // checkContinueAtTheEnd (Java behavior).
    assert!(
        commands
            .iter()
            .any(|item| item.as_any().downcast_ref::<TrueItem>().is_some()),
        "loop body contains the emitted TrueItem"
    );
    assert!(
        !commands
            .iter()
            .any(|item| item.as_any().downcast_ref::<ContinueItem>().is_some()),
        "trailing ContinueItem stripped by checkContinueAtTheEnd"
    );
}

/// FLEX-239: `handleLoop` walks the loop-break part at the
/// end (Graph.java handleLoop tail). When that walk enters
/// a nested loop whose precontinue walk is discarded (a
/// Block item in the precontinue commands), the phase
/// restore `borrow_mut`s every loop in `cx.loops` — the
/// outer loop included. The outer loop's Ref must not be
/// held across that walk: an `if let` scrutinee borrow in
/// Rust spans the whole block, so the break part must be
/// hoisted into its own statement first (Java reads the
/// field directly).
#[test]
fn handle_loop_break_walk_nested_precontinue_restore() {
    let insns: Vec<StubInsn> = (0..9).map(|_| StubInsn::nop()).collect();
    let code = StubCode::rc_pushing(insns);
    let mut graph = Graph::new(None, Some(code.clone()), Vec::new(), 0);
    let b_part = GraphPart::new(0, 0);
    let inner_head = GraphPart::new(1, 1);
    let inner_body = GraphPart::new(2, 2);
    let pre_part = GraphPart::new(3, 3);
    let branch_t = GraphPart::new(4, 4);
    let branch_f = GraphPart::new(5, 5);
    let join = GraphPart::new(6, 6);
    let outer_head = GraphPart::new(7, 7);
    let inner_exit = GraphPart::new(8, 8);
    link(&b_part, std::slice::from_ref(&inner_head));
    link(&inner_head, std::slice::from_ref(&inner_body));
    link(&inner_body, std::slice::from_ref(&inner_head));
    link(&pre_part, &[branch_t.clone(), branch_f.clone()]);
    link(&branch_t, std::slice::from_ref(&join));
    link(&branch_f, std::slice::from_ref(&join));
    link(&join, std::slice::from_ref(&inner_head));
    let all_parts = vec![
        b_part.clone(),
        inner_head.clone(),
        inner_body.clone(),
        pre_part.clone(),
        branch_t,
        branch_f,
        join.clone(),
        outer_head.clone(),
        inner_exit.clone(),
    ];
    let outer = Loop::new(1, Some(outer_head), Some(b_part.clone()));
    let inner = Loop::new(2, Some(inner_head.clone()), Some(inner_exit));
    inner.borrow_mut().loop_pre_continue = Some(pre_part);
    let ret = cmd_list_new();
    let universal = UniversalLoopItem::new(None, None, None, outer.clone(), Some(Vec::new()));
    cmd_push(&ret, universal.clone_box());
    let data = LoopLocalData::new(
        Some(b_part),
        true,
        Some(universal.clone_box()),
        cmd_list_new(),
        None,
        Some(outer.clone()),
        false,
        false,
        cmd_list_new(),
        Vec::new(),
        Vec::new(),
        ret,
        None,
    );
    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    storage.loops = vec![outer.clone(), inner.clone()];
    {
        let mut cx = storage.cx(&local_data, &all_parts);
        graph.handle_loop(&mut cx, data, 0);
    }
    assert_eq!(outer.borrow().phase, 2, "outer loop finalized");
}

#[test]
fn handle_switch_independent_terminal_cases() {
    let code = StubCode::rc(vec![StubInsn::exit(), StubInsn::exit(), StubInsn::exit()]);
    let mut graph = Graph::new(None, Some(code.clone()), Vec::new(), 0);
    let default_part = GraphPart::new(0, 0);
    let case1 = GraphPart::new(1, 1);
    let case2 = GraphPart::new(2, 2);
    let all_parts = vec![default_part.clone(), case1.clone(), case2.clone()];
    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    let mut stack = TranslateStack::new(None);
    let case_values_map: Vec<Box<dyn GraphTargetItem>> = vec![
        Box::new(TrueItem::new(None, None, None)),
        Box::new(TrueItem::new(None, None, None)),
        Box::new(DefaultItem::new(None)),
    ];

    let (switch_item, _next, _ti) = {
        let mut cx = storage.cx(&local_data, &all_parts);
        graph.handle_switch(
            &mut cx,
            Box::new(TrueItem::new(None, None, None)),
            None,
            &mut stack,
            &[],
            &[],
            &case_values_map,
            &default_part,
            &[case1.clone(), case2.clone(), default_part.clone()],
            0,
        )
    };
    // fixSwitchEnd drops the empty default clause (Java).
    assert_eq!(switch_item.case_values.len(), 2);
    assert_eq!(switch_item.values_mapping, vec![0, 1]);
    assert_eq!(switch_item.case_commands.len(), 2);
}
