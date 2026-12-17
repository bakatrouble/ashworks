// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3b tests: `Avm2Graph` exception entries,
//! simple hooks, `translate_via_graph` straight line.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::{Avm2Graph, translate_via_graph};
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::scope_stack::ScopeStack;
use ffdec_lib::graph::throw_state::ThrowState;

use crate::avm2_property_fixture::make_abc;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

#[test]
fn exception_entries_from_body() {
    // One method body with one exception range.
    let body = abc::structured::MethodBody {
        method: 0,
        max_stack: 1,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![abc::structured::Exception {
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
    let graph = Graph::new_with_hooks(None, None, Vec::new(), 0, hooks);
    assert!(graph.can_resolve_pops_after_exit_ifs());
    let mut throw_state = ThrowState::new(0);
    assert!(graph.can_be_break_candidate(
        &ffdec_lib::flash::base_local_data::BaseLocalDataBase::new(),
        &part,
        &[throw_state.clone()]
    ));
    throw_state.target_part = Some(target.clone());
    assert!(!graph.can_be_break_candidate(
        &ffdec_lib::flash::base_local_data::BaseLocalDataBase::new(),
        &target,
        &[throw_state]
    ));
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
        translate_via_graph(
            HashSet::new(),
            10,
            second_pass,
            Vec::new(),
            None,
            "test",
            Rc::new(RefCell::new(code.clone())),
            abc.clone(),
            Some(Rc::new(abc::structured::MethodBody {
                method: 0,
                max_stack: 1,
                max_locals: 2,
                init_scope_depth: 0,
                max_scope_depth: 0,
                code: Vec::new(),
                exceptions: Vec::new(),
                traits: Vec::new(),
            })),
            false,
            0,
            -1,
            Rc::new(RefCell::new(HashMap::new())),
            Rc::new(RefCell::new(ScopeStack::new(true))),
            HashMap::new(),
            Rc::new(RefCell::new(HashMap::new())),
            Vec::new(),
            0,
            Rc::new(RefCell::new(HashMap::new())),
            false,
        )
    };
    let items = match run(None) {
        Ok(items) => items,
        Err(second_pass) => {
            let data = second_pass.get_data().clone();
            run(Some(data)).expect("second pass ok")
        }
    };
    assert!(
        items.iter().any(|item| item
            .as_any()
            .downcast_ref::<
                ffdec_lib::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item,
            >()
            .is_some()
            || item
                .as_any()
                .downcast_ref::<
                    ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item,
                >()
                .is_some()),
        "setlocal or declaration produced, got {} items",
        items.len()
    );
}
