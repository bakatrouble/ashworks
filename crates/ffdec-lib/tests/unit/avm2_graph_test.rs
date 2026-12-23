// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Avm2Graph` exception entries,
//! simple hooks, `translate_via_graph` straight line.

use ffdec_lib::flash::abc::avm2::graph::TranslateViaGraphInputs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::{Avm2CodeDupExt, Avm2CodeStatsExt};
use ffdec_lib::flash::abc::avm2::graph::{Avm2Graph, translate_via_graph};
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::graph::throw_state::ThrowState;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::flash::base_local_data::BaseLocalData;
use ffdec_lib::flash::base_local_data::BaseLocalDataBase;
use ffdec_lib::graph::fast_hasher::fast_hash_map;
use ffdec_lib::graph::hooks::loop_hooks::after_get_loops;
use ffdec_lib::graph::hooks::loop_hooks::before_get_loops;
use ffdec_lib::graph::hooks::loop_hooks::can_be_break_candidate;
use ffdec_lib::graph::hooks::loop_hooks::can_handle_visited;
use ffdec_lib::graph::hooks::loop_hooks::get_throw_states;
use ffdec_lib::graph::hooks::loop_hooks::is_part_empty;
use ffdec_lib::graph::hooks::loop_hooks::is_part_return_only;
use ffdec_lib::graph::hooks::loop_hooks::part_is_switch;
use ffdec_lib::graph::new_graph_context_with_hooks;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

#[test]
fn exception_entries_from_body() {
    // One method body with one exception range.
    let body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 1,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![ash_abc_core::structured::Exception {
            from_offset: 0,
            to_offset: 2,
            target_offset: 2,
            type_name: 0,
            variable_name: 0,
        }],
        traits: Vec::new(),
    };
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![1]));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let entries = Avm2Graph::get_exception_entries(&code, &body);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].start, 0);
    assert_eq!(entries[0].end, 1);
    assert_eq!(entries[0].target, 1);
}

#[test]
fn simple_hooks_via_graph_dispatch() {
    use ffdec_lib::graph::graph_part::GraphPart;

    let part = GraphPart::new(0, 0);
    let target = GraphPart::new(2, 2);
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 0,
        abc_index: None,
    });
    let graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks);
    let mut throw_state = ThrowState::new(0);
    assert!(can_be_break_candidate(
        &graph,
        &BaseLocalDataBase::new(),
        &part,
        &[throw_state.clone()]
    ));
    throw_state.target_part = Some(target.clone());
    assert!(!can_be_break_candidate(
        &graph,
        &BaseLocalDataBase::new(),
        &target,
        &[throw_state]
    ));
}

#[test]
fn before_get_loops_calculates_local_usages() {
    use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
    use ffdec_lib::graph::graph_part::GraphPart;

    // pushbyte 1; setlocal 1; getlocal 1; pop; returnvoid
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![1]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::GetLocal1, Vec::new()));
    code.code.push(ins(avm2_instructions::Pop, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();

    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(code)),
        abc: Rc::new(make_abc()),
        body: Some(Rc::new(ash_abc_core::structured::MethodBody {
            method: 0,
            max_stack: 1,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: Vec::new(),
            exceptions: Vec::new(),
            traits: Vec::new(),
        })),
        swf_version: 10,
        abc_index: None,
    });
    let mut graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks);
    let part = GraphPart::new(0, 4);
    let all_parts = vec![part.clone()];
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(Avm2LocalData::new()));
    let mut throw_states: Vec<ThrowState> = Vec::new();
    before_get_loops(&mut graph, &cell, None, &all_parts, &mut throw_states);
    {
        let borrowed = cell.borrow();
        let data = borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .expect("avm2 local data");
        assert!(data.in_get_loops);
        let usages = data.set_local_pos_to_get_local_pos.borrow();
        assert_eq!(usages.get(&1).map(HashSet::len), Some(1));
        assert!(
            usages[&1].contains(&2),
            "getlocal at ip 2 uses setlocal at ip 1"
        );
    }
    after_get_loops(&graph, &cell, None, &all_parts);
    let borrowed = cell.borrow();
    assert!(
        !borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .expect("avm2 local data")
            .in_get_loops
    );
}

#[test]
fn get_stats_unknown_opcode_stack_neutral() {
    // an undocumented UNKNOWN_STACK opcode (sweep,
    // 0xFC) in a body must not abort `getStats`:
    // `walkCode` reads its stack delta, which Java throws
    // UnsupportedOperationException for; the port is neutral.
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![1]));
    code.code.push(ins(avm2_instructions::Sweep, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let abc = make_abc();
    let body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 1,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    };
    let stats = code
        .get_stats(&abc, &body, 0, false)
        .expect("sweep body still gets stats");
    assert_eq!(stats.instruction_stats[2].stack_pos, 1);
    assert_eq!(stats.max_stack, 1);
}

#[test]
fn get_stats_and_throw_states_smoke() {
    use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
    use ffdec_lib::graph::graph_part::{GraphPart, part_eq};

    // pushbyte 1; setlocal 1; getlocal 1; returnvoid
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![1]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::GetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let abc = make_abc();
    // Non-finally catch: type_name != 0.
    let body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![ash_abc_core::structured::Exception {
            from_offset: 0,
            to_offset: 5,
            target_offset: 2,
            type_name: 1,
            variable_name: 0,
        }],
        traits: Vec::new(),
    };
    let stats = code
        .get_stats(&abc, &body, 0, false)
        .expect("stats computed");
    assert!(stats.max_local >= 2, "setlocal1/getlocal1 seen");
    assert_eq!(stats.instruction_stats[1].stack_pos, 1);

    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(code)),
        abc: Rc::new(abc),
        body: Some(Rc::new(body)),
        swf_version: 10,
        abc_index: None,
    });
    let mut graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks);
    let part = GraphPart::new(0, 3);
    let all_parts = vec![part.clone()];
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(Avm2LocalData::new()));
    let throw_states = get_throw_states(&mut graph, &cell, &all_parts);
    assert_eq!(throw_states.len(), 1);
    assert_eq!(throw_states[0].exception_id, 0);
    assert!(
        throw_states[0]
            .throwing_parts
            .iter()
            .any(|throwing| part_eq(throwing, &part)),
        "try part recorded as throwing"
    );
    let borrowed = cell.borrow();
    assert!(
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .expect("avm2 local data")
            .code_stats
            .is_some(),
        "code stats stored on local data"
    );
}

#[test]
fn is_part_return_only_and_can_handle_visited() {
    use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
    use ffdec_lib::graph::graph_part::GraphPart;

    // label; returnvoid  -> return only
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::Label, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(code)),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks);
    let part = GraphPart::new(0, 1);
    assert!(is_part_return_only(&graph, &part));
    let data = Avm2LocalData::new();
    assert!(
        !can_handle_visited(&graph, &data, &part),
        "return-only parts are not handled as visited"
    );

    // pop; returnvoid -> not return only
    let mut code2 = Avm2Code::new();
    code2.code.push(ins(avm2_instructions::Pop, Vec::new()));
    code2
        .code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code2.mark_offsets();
    let hooks2 = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(code2)),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph2 = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks2);
    assert!(!is_part_return_only(&graph2, &part));
    assert!(can_handle_visited(&graph2, &data, &part));
}

#[test]
fn switch_and_part_hooks() {
    use ffdec_lib::graph::graph_part::GraphPart;

    // pushbyte 1; lookupswitch ...  (part ends at switch)
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![1]));
    code.code
        .push(ins(avm2_instructions::LookupSwitch, vec![0, 0]));
    code.mark_offsets();
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(code)),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks);
    let switch_part = GraphPart::new(0, 1);
    let plain_part = GraphPart::new(0, 0);
    assert!(part_is_switch(&graph, &switch_part));
    assert!(!part_is_switch(&graph, &plain_part));
    assert!(!is_part_empty(&graph, &GraphPart::new(0, 0)));
}

#[test]
fn translate_via_graph_straight_line() {
    let abc = Rc::new(make_abc());
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();

    let run = |second_pass| {
        translate_via_graph(TranslateViaGraphInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            second_pass_data: second_pass,
            call_stack: Vec::new(),
            abc_index: None,
            path: "test",
            code: Rc::new(RefCell::new(code.dup())),
            abc: abc.clone(),
            body: Some(Rc::new(ash_abc_core::structured::MethodBody {
                method: 0,
                max_stack: 1,
                max_locals: 2,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: Vec::new(),
                exceptions: Vec::new(),
                traits: Vec::new(),
            })),
            is_static: false,
            script_index: 0,
            class_index: -1,
            local_regs: Rc::new(RefCell::new(fast_hash_map())),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            local_reg_names: HashMap::new(),
            local_reg_types: Rc::new(RefCell::new(fast_hash_map())),
            fully_qualified_names: Vec::new(),
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            this_has_default_to_primitive: false,
            seen_methods: HashSet::new(),
        })
    };
    let items = match run(None) {
        Ok((items, _final_data)) => items,
        Err(second_pass) => {
            let data = second_pass.get_data().clone();
            run(Some(data)).expect("second pass ok").0
        }
    };
    assert!(
        items.iter().any(|item| {
            matches!(
                item,
                ffdec_lib::ir::Stmt::CapturedDecl { .. }
                    | ffdec_lib::ir::Stmt::TempDecl { .. }
                    | ffdec_lib::ir::Stmt::AssignLocal { .. }
            ) || matches!(item, ffdec_lib::ir::Stmt::Expr(expr) if matches!(expr.kind, ffdec_lib::ir::ExprKind::AssignLocal { .. }))
        }),
        "setlocal or declaration produced, got {} items",
        items.len()
    );
}
