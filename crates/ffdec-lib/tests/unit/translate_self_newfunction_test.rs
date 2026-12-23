// SPDX-License-Identifier: LGPL-3.0-or-later
//!  regression test: translating a body that pops
//! its own `newfunction` item must terminate (seenMethods
//! threaded into the translate LocalData).

use ffdec_lib::flash::abc::avm2::graph::TranslateViaGraphInputs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2CodeDupExt;
use ffdec_lib::flash::abc::avm2::graph::translate_via_graph;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::graph::scope_stack::ScopeStack;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::graph::fast_hasher::fast_hash_map;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

#[test]
fn translate_via_graph_self_newfunction_terminates() {
    // `newfunction 0; coerce_a; pop; returnvoid` in
    // body 0. Translating the `coerce_a` pops the newfunction
    // item and converts it to IR, whose render re-translates
    // body 0 — which pops the same item again. With
    // seenMethods threaded into the translate LocalData the
    // nested-function render hits the appendTo recursion
    // guard (`undefined /* recursive function reference */`)
    // and translation terminates. Without the threading the
    // same cycle recursed unboundedly in humvszerg2.swf
    // (sweep idx 19009: native stack-overflow abort).
    let mut abc_struct = make_abc();
    // Body 0 carries the same bytecode (`newfunction 0;
    // coerce_a; pop; returnvoid`) so the nested-function
    // render re-translates the very body being translated.
    abc_struct
        .bodies
        .push(ash_abc_core::structured::MethodBody {
            method: 0,
            max_stack: 1,
            max_locals: 1,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x40, 0x00, 0x82, 0x29, 0x47],
            exceptions: Vec::new(),
            traits: Vec::new(),
        });
    let abc = Rc::new(abc_struct);
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::NewFunction, vec![0]));
    code.code.push(ins(avm2_instructions::CoerceA, Vec::new()));
    code.code.push(ins(avm2_instructions::Pop, Vec::new()));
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
                max_locals: 1,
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
            seen_methods: HashSet::from([0]),
        })
    };
    let items = match run(None) {
        Ok((items, _final_data)) => items,
        Err(second_pass) => {
            let data = second_pass.get_data().clone();
            run(Some(data)).expect("second pass ok").0
        }
    };
    assert!(!items.is_empty());
}
