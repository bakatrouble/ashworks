// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Graph.printGraph` (linear walk + script-end
//! append, loop entry/handleLoop over a self-edge loop) and
//! `Graph.handleSwitch` (independent terminal cases), over the
//! stub source in `graph_test` (split for the <400-line layout
//! gate).

use ffdec_lib::graph::loops::loop_local_data::LoopLocalDataInputs;
use ffdec_lib::graph::print::print_stack_ref::PrintGraphInputs;
use ffdec_lib::graph::switches::handle_switch::SwitchInputs;
use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef};
use ffdec_lib::graph::loop_::{Loop, LoopRef};
use ffdec_lib::graph::loops::loop_local_data::LoopLocalData;
use ffdec_lib::graph::print::print_state::{PrintCx, PrintInputs, PrintOutput};
use ffdec_lib::graph::throw_state::ThrowState;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::helpers::reference::Reference;
use ffdec_lib::ir::print_arena::{StmtList, empty_stmt_list, sl_push, sl_snapshot};
use ffdec_lib::ir::{Expr, ExprKind, Lit, Stmt};

use crate::graph_test::{StubCode, StubInsn, link};
use ffdec_lib::graph::finalize::loop_finalize::get_loops;
use ffdec_lib::graph::loops::handle_loop::handle_loop;
use ffdec_lib::graph::new_graph_context;
use ffdec_lib::graph::print::print_stack_ref::print_graph;
use ffdec_lib::graph::switches::handle_switch::handle_switch;

/// Builds the `printGraph` context with test-owned storage;
/// the storage outlives the call in each test via locals kept
/// after construction (see `PrintCx` borrows).
struct CxStorage {
    has_empty: Reference<bool>,
    found_gotos: Vec<Option<String>>,
    part_codes: Vec<(GraphPartRef, StmtList)>,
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
            output: PrintOutput {
                found_gotos: &mut self.found_gotos,
                part_codes: &mut self.part_codes,
                part_code_pos: &mut self.part_code_pos,
                visited: &mut self.visited,
                loops: &mut self.loops,
            },
            inputs: PrintInputs {
                has_empty_stack_pops: &self.has_empty,
                local_data,
                all_parts,
                throw_states: &mut self.throw_states,
                static_operation: 0,
                path: None,
            },
        }
    }
}

fn local_data_cell() -> Rc<RefCell<dyn BaseLocalData>> {
    Rc::new(RefCell::new(BaseLocalDataBase::new()))
}

#[test]
fn print_graph_linear_appends_script_end() {
    let code = StubCode::rc(vec![StubInsn::nop(), StubInsn::nop(), StubInsn::exit()]);
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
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
        print_graph(
            &mut graph,
            &mut cx,
            &mut stack,
            &PrintGraphInputs {
                parent: None,
                part: Some(p0.clone()),
                stop_part: None,
                stop_part_kind: None,
                ret: None,
                recursion_level: 0,
            },
        )
    };
    let items = sl_snapshot(&ret);
    assert!(
        items.iter().any(|item| matches!(item, Stmt::ScriptEnd(_))),
        "linear printGraph ends with ScriptEnd, got {} items",
        items.len()
    );
    // All three parts were visited exactly once.
    assert_eq!(storage.visited.len(), 3);
}

#[test]
fn print_graph_self_loop_wraps_body_in_loop_item() {
    let code = StubCode::rc_emitting(vec![StubInsn::nop(), StubInsn::exit()]);
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let p0 = GraphPart::new(0, 0);
    let p1 = GraphPart::new(1, 1);
    // p0 -> p1 -> p1 (self-edge loop, no exit part).
    link(&p0, std::slice::from_ref(&p1));
    link(&p1, std::slice::from_ref(&p1));
    let all_parts = vec![p0.clone(), p1.clone()];

    let ld = BaseLocalDataBase::new();
    let mut loops: Vec<LoopRef> = Vec::new();
    let mut throw_states: Vec<ThrowState> = Vec::new();
    get_loops(&mut graph, &ld, &p0, &mut loops, &mut throw_states, None);
    assert_eq!(loops.len(), 1, "self-edge detected as one loop");

    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    storage.loops = loops;
    let mut stack = TranslateStack::new(None);
    let ret = {
        let mut cx = storage.cx(&local_data, &all_parts);
        print_graph(
            &mut graph,
            &mut cx,
            &mut stack,
            &PrintGraphInputs {
                parent: None,
                part: Some(p0.clone()),
                stop_part: None,
                stop_part_kind: None,
                ret: None,
                recursion_level: 0,
            },
        )
    };
    let items = sl_snapshot(&ret);
    let loop_item = items
        .iter()
        .find(|item| matches!(item, Stmt::UniversalLoop { .. }))
        .expect("ret contains the (possibly re-typed) loop placeholder");
    assert!(
        matches!(loop_item, Stmt::UniversalLoop { .. }),
        "unrecognized nop body stays a UniversalLoop"
    );

    // The loop body (captured through handleLoop's write-back)
    // ends with the continue emitted at the loop boundary.
    let owned = sl_snapshot(&ret);
    let Stmt::UniversalLoop { body: commands, .. } = owned
        .iter()
        .find(|item| matches!(item, Stmt::UniversalLoop { .. }))
        .expect("universal loop")
    else {
        panic!("universal loop");
    };
    // The emitted body item survives handleLoop; the trailing
    // boundary Continue is stripped by
    // checkContinueAtTheEnd (Java behavior).
    assert!(
        commands.iter().any(|item| {
            matches!(item, Stmt::Push { value: Some(value), .. } | Stmt::Expr(value) if matches!(value.kind, ExprKind::Lit(Lit::Bool(true))))
        }),
        "loop body contains the emitted true literal"
    );
    assert!(
        !commands
            .iter()
            .any(|item| matches!(item, Stmt::Continue { .. })),
        "trailing Continue stripped by checkContinueAtTheEnd"
    );
}

/// `handleLoop` walks the loop-break part at the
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
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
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
    let ret = empty_stmt_list();
    let universal = Stmt::UniversalLoop {
        cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
        body: Vec::new(),
        label: None,
        loop_id: 1,
        line: 0,
    };
    sl_push(&ret, universal.clone());
    let data = LoopLocalData::new(
        empty_stmt_list(),
        Vec::new(),
        Vec::new(),
        ret,
        None,
        &LoopLocalDataInputs {
            part: Some(b_part),
            is_loop: true,
            loop_item: Some(universal.clone()),
            commands: empty_stmt_list(),
            li: None,
            current_loop: Some(outer.clone()),
            loop_type_found: false,
            do_while_candidate: false,
        },
    );
    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    storage.loops = vec![outer.clone(), inner.clone()];
    {
        let mut cx = storage.cx(&local_data, &all_parts);
        handle_loop(&mut graph, &mut cx, data, 0);
    }
    assert_eq!(outer.borrow().phase, 2, "outer loop finalized");
}

#[test]
fn handle_switch_independent_terminal_cases() {
    let code = StubCode::rc(vec![StubInsn::exit(), StubInsn::exit(), StubInsn::exit()]);
    let mut graph = new_graph_context(None, Some(code.clone()), Vec::new(), 0);
    let default_part = GraphPart::new(0, 0);
    let case1 = GraphPart::new(1, 1);
    let case2 = GraphPart::new(2, 2);
    let all_parts = vec![default_part.clone(), case1.clone(), case2.clone()];
    let local_data = local_data_cell();
    let mut storage = CxStorage::new();
    let mut stack = TranslateStack::new(None);
    let true_expr = Expr::new(ExprKind::Lit(Lit::Bool(true)));
    let case_values_map: Vec<ffdec_lib::ir::ExprRef> = vec![
        true_expr.clone(),
        true_expr.clone(),
        Expr::new(ExprKind::Default),
    ];

    let (switch_stmt, _next, _ti) = {
        let mut cx = storage.cx(&local_data, &all_parts);
        handle_switch(
            &mut graph,
            &mut cx,
            true_expr,
            &mut stack,
            &SwitchInputs {
                stop_part: &[],
                stop_part_kind: &[],
                case_values_map: &case_values_map,
                default_part: &default_part,
                case_body_parts_in: &[case1.clone(), case2.clone(), default_part.clone()],
                recursion_level: 0,
            },
        )
    };
    // fixSwitchEnd drops the empty default clause (Java).
    let Stmt::Switch { cases, .. } = &switch_stmt else {
        panic!("switch stmt");
    };
    assert_eq!(cases.len(), 2);
    assert_eq!(cases.iter().map(|case| case.values.len()).sum::<usize>(), 2);
}
